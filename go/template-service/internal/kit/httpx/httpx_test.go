package httpx

import (
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

func TestEnvelopeOmitsEmptyFields(t *testing.T) {
	for _, tc := range []struct {
		env  Envelope
		want string
	}{
		{Envelope{Success: true, Data: 1}, `{"success":true,"data":1}`},
		{Envelope{Success: false, Error: "nope"}, `{"success":false,"error":"nope"}`},
	} {
		got, _ := json.Marshal(tc.env)
		if string(got) != tc.want {
			t.Errorf("got %s, want %s", got, tc.want)
		}
	}
}

func TestParsePagingClamps(t *testing.T) {
	for query, want := range map[string]Paging{
		"":                      {1, 20},
		"?page=0&per_page=500":  {1, 100},
		"?page=3&per_page=10":   {3, 10},
		"?page=-2&per_page=-10": {1, 1},
	} {
		got, err := ParsePaging(httptest.NewRequest(http.MethodGet, "/x"+query, nil))
		if err != nil || got != want {
			t.Errorf("%q: got %+v %v, want %+v", query, got, err, want)
		}
	}
	if got := (Paging{3, 10}).Offset(); got != 20 {
		t.Errorf("offset: %d", got)
	}
	if _, err := ParsePaging(httptest.NewRequest(http.MethodGet, "/x?page=one", nil)); err == nil {
		t.Error("non-number page should fail")
	}
}

func TestAPIKeyMatches(t *testing.T) {
	h := func(k, v string) http.Header { return http.Header{k: []string{v}} }
	cases := []struct {
		header http.Header
		want   bool
	}{
		{h("X-Api-Key", "s3cret"), true},
		{h("Authorization", "Bearer s3cret"), true},
		{h("X-Api-Key", "wrong"), false},
		{h("X-Api-Key", "s3"), false},
		{h("Authorization", "Basic s3cret"), false},
		{h("Authorization", "s3cret"), false},
		{http.Header{}, false},
	}
	for _, c := range cases {
		if got := APIKeyMatches(c.header, "s3cret"); got != c.want {
			t.Errorf("%v: got %v", c.header, got)
		}
	}
}

func TestErrorMapping(t *testing.T) {
	cases := []struct {
		err     error
		status  int
		message string
	}{
		{NotFound("item %d not found", 7), 404, "item 7 not found"},
		{pgx.ErrNoRows, 404, "Resource not found"},
		{&pgconn.PgError{Code: "23505"}, 409, "Resource already exists"},
		{&pgconn.PgError{Code: "42P01", Message: "relation secret_table does not exist"}, 500, "Internal database error"},
		{errors.New("connection string has password=hunter2"), 500, "Internal server error"},
	}
	for _, c := range cases {
		rec := httptest.NewRecorder()
		WriteError(rec, httptest.NewRequest(http.MethodGet, "/", nil), c.err)
		var body Envelope
		_ = json.Unmarshal(rec.Body.Bytes(), &body)
		if rec.Code != c.status || body.Error != c.message || body.Success {
			t.Errorf("%v: got %d %+v", c.err, rec.Code, body)
		}
	}
}

func TestRecover(t *testing.T) {
	rec := httptest.NewRecorder()
	Recover(http.HandlerFunc(func(http.ResponseWriter, *http.Request) { panic("boom") })).
		ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/", nil))
	if rec.Code != 500 || rec.Body.String() != "{\"success\":false,\"error\":\"Internal server error\"}\n" {
		t.Fatalf("got %d %s", rec.Code, rec.Body)
	}
}
