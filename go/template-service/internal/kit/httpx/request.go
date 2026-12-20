package httpx

import (
	"crypto/subtle"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"strconv"
	"strings"
)

// MaxBodyBytes caps request bodies read by DecodeJSON.
const MaxBodyBytes = 1 << 20

// DecodeJSON reads one JSON object into dst. Unknown fields, trailing data
// and bodies over MaxBodyBytes are rejected with a 400.
func DecodeJSON(w http.ResponseWriter, r *http.Request, dst any) error {
	dec := json.NewDecoder(http.MaxBytesReader(w, r.Body, MaxBodyBytes))
	dec.DisallowUnknownFields()
	if err := dec.Decode(dst); err != nil {
		var maxErr *http.MaxBytesError
		switch {
		case errors.As(err, &maxErr):
			return &Error{http.StatusRequestEntityTooLarge, "request body too large"}
		case errors.Is(err, io.EOF):
			return BadRequest("request body must not be empty")
		default:
			return BadRequest("invalid JSON body: %s", strings.TrimPrefix(err.Error(), "json: "))
		}
	}
	if dec.More() {
		return BadRequest("request body must contain one JSON object")
	}
	return nil
}

// Paging is the normalised ?page=&per_page= query: page >= 1, per_page in
// 1..100 (default 20).
type Paging struct {
	Page    int
	PerPage int
}

// Offset is the number of rows to skip.
func (p Paging) Offset() int { return (p.Page - 1) * p.PerPage }

// ParsePaging reads ?page= and ?per_page=. Out-of-range values are clamped;
// non-numbers are a 400.
func ParsePaging(r *http.Request) (Paging, error) {
	page, err := queryInt(r, "page", 1)
	if err != nil {
		return Paging{}, err
	}
	perPage, err := queryInt(r, "per_page", 20)
	if err != nil {
		return Paging{}, err
	}
	return Paging{Page: max(page, 1), PerPage: min(max(perPage, 1), 100)}, nil
}

func queryInt(r *http.Request, key string, def int) (int, error) {
	v := r.URL.Query().Get(key)
	if v == "" {
		return def, nil
	}
	n, err := strconv.Atoi(v)
	if err != nil {
		return 0, BadRequest("%s must be an integer", key)
	}
	return n, nil
}

// RequireAPIKey rejects requests without `X-API-KEY: <key>` or
// `Authorization: Bearer <key>` with a 401.
func RequireAPIKey(key string, next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !APIKeyMatches(r.Header, key) {
			Fail(w, http.StatusUnauthorized, "Missing or invalid API key")
			return
		}
		next.ServeHTTP(w, r)
	})
}

// APIKeyMatches reports whether h carries expected, compared in constant time.
func APIKeyMatches(h http.Header, expected string) bool {
	presented := h.Get("X-API-KEY")
	if presented == "" {
		if token, ok := strings.CutPrefix(h.Get("Authorization"), "Bearer "); ok {
			presented = token
		}
	}
	presented = strings.TrimSpace(presented)
	return presented != "" && subtle.ConstantTimeCompare([]byte(presented), []byte(expected)) == 1
}

// Recover turns a panic in a handler into a logged 500.
func Recover(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		defer func() {
			if v := recover(); v != nil {
				if err, ok := v.(error); ok && errors.Is(err, http.ErrAbortHandler) {
					panic(v) // net/http's way to abort a response; let it through
				}
				slog.ErrorContext(r.Context(), "handler panicked", "method", r.Method, "path", r.URL.Path, "panic", fmt.Sprint(v))
				Fail(w, http.StatusInternalServerError, "Internal server error")
			}
		}()
		next.ServeHTTP(w, r)
	})
}
