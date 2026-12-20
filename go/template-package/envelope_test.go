package templatepackage

import (
	"encoding/json"
	"errors"
	"testing"
)

func TestEnvelopeOmitsEmptyFields(t *testing.T) {
	ok, _ := json.Marshal(OK(1))
	fail, _ := json.Marshal(Fail[int]("nope"))
	if string(ok) != `{"success":true,"data":1}` || string(fail) != `{"success":false,"error":"nope"}` {
		t.Fatalf("got %s and %s", ok, fail)
	}
}

func TestUnwrap(t *testing.T) {
	type item struct {
		ID int `json:"id"`
	}
	cases := []struct {
		body    string
		want    item
		wantErr string
	}{
		{`{"success":true,"data":{"id":7}}`, item{7}, ""},
		{`{"success":false,"error":"item not found"}`, item{}, "item not found"},
		{`{"success":false}`, item{}, "request failed"},
		{`{"success":true}`, item{}, ErrMissingData.Error()},
	}
	for _, c := range cases {
		var res Response[item]
		if err := json.Unmarshal([]byte(c.body), &res); err != nil {
			t.Fatal(err)
		}
		got, err := res.Unwrap()
		if got != c.want || (err == nil) != (c.wantErr == "") || (err != nil && err.Error() != c.wantErr) {
			t.Errorf("%s: got %+v, %v", c.body, got, err)
		}
	}

	var res Response[item]
	_ = json.Unmarshal([]byte(`{"success":false,"error":"x"}`), &res)
	_, err := res.Unwrap()
	var se *ServiceError
	if !errors.As(err, &se) {
		t.Fatalf("want *ServiceError, got %T", err)
	}
}

func TestPaginatedMatchesTheServiceShape(t *testing.T) {
	body, _ := json.Marshal(OK(Paginated[string]{Items: []string{"a"}, Total: 1, Page: 1, PerPage: 20}))
	want := `{"success":true,"data":{"items":["a"],"total":1,"page":1,"per_page":20}}`
	if string(body) != want {
		t.Fatalf("got %s", body)
	}
}
