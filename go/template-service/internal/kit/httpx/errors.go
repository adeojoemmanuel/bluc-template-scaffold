package httpx

import (
	"errors"
	"fmt"
	"log/slog"
	"net/http"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

// Error is an error with an HTTP status and a message that is safe to show
// to callers. Return one from a handler for every expected failure.
type Error struct {
	Status  int
	Message string
}

func (e *Error) Error() string { return e.Message }

func BadRequest(format string, args ...any) *Error {
	return &Error{http.StatusBadRequest, fmt.Sprintf(format, args...)}
}

func NotFound(format string, args ...any) *Error {
	return &Error{http.StatusNotFound, fmt.Sprintf(format, args...)}
}

func Conflict(format string, args ...any) *Error {
	return &Error{http.StatusConflict, fmt.Sprintf(format, args...)}
}

// HandlerFunc is an http.HandlerFunc that returns an error. Wrap it with
// Handle to turn the error into the standard envelope.
type HandlerFunc func(w http.ResponseWriter, r *http.Request) error

// Handle adapts h to http.Handler, writing any returned error with WriteError.
func Handle(h HandlerFunc) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if err := h(w, r); err != nil {
			WriteError(w, r, err)
		}
	})
}

// WriteError maps err to a status and the error envelope:
//
//   - *Error keeps its status and message.
//   - pgx.ErrNoRows becomes 404, a Postgres unique violation 409.
//   - Anything else is a 500. Its details are logged and never sent to the caller.
func WriteError(w http.ResponseWriter, r *http.Request, err error) {
	status, message := describe(err)
	if status >= 500 {
		slog.ErrorContext(r.Context(), "request failed", "method", r.Method, "path", r.URL.Path, "error", err)
	}
	Fail(w, status, message)
}

func describe(err error) (int, string) {
	var apiErr *Error
	if errors.As(err, &apiErr) {
		if apiErr.Status >= 500 {
			return apiErr.Status, "Internal server error"
		}
		return apiErr.Status, apiErr.Message
	}
	if errors.Is(err, pgx.ErrNoRows) {
		return http.StatusNotFound, "Resource not found"
	}
	var pgErr *pgconn.PgError
	if errors.As(err, &pgErr) {
		if pgErr.Code == "23505" { // unique_violation
			return http.StatusConflict, "Resource already exists"
		}
		return http.StatusInternalServerError, "Internal database error"
	}
	return http.StatusInternalServerError, "Internal server error"
}
