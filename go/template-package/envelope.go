package templatepackage

import "errors"

// Response is the envelope every Bluchain service returns:
// {"success": true, "data": T} or {"success": false, "error": "..."}.
// Empty fields are omitted from the JSON.
type Response[T any] struct {
	Success bool   `json:"success"`
	Data    *T     `json:"data,omitempty"`
	Error   string `json:"error,omitempty"`
}

// OK returns a successful Response carrying data.
func OK[T any](data T) Response[T] {
	return Response[T]{Success: true, Data: &data}
}

// Fail returns a failed Response carrying message.
func Fail[T any](message string) Response[T] {
	return Response[T]{Success: false, Error: message}
}

// ErrMissingData is returned by Unwrap when success is true but data is absent.
var ErrMissingData = errors.New("successful response has no data")

// ServiceError is the failure a service reported in its envelope.
type ServiceError struct {
	Message string
}

func (e *ServiceError) Error() string { return e.Message }

// Unwrap returns data from a successful response, a *ServiceError with the
// service's message from a failed one, or ErrMissingData.
func (r Response[T]) Unwrap() (T, error) {
	var zero T
	switch {
	case !r.Success && r.Error != "":
		return zero, &ServiceError{Message: r.Error}
	case !r.Success:
		return zero, &ServiceError{Message: "request failed"}
	case r.Data == nil:
		return zero, ErrMissingData
	default:
		return *r.Data, nil
	}
}

// Paginated is a page of results, as list endpoints return it inside data.
type Paginated[T any] struct {
	Items   []T   `json:"items"`
	Total   int64 `json:"total"`
	Page    int   `json:"page"`
	PerPage int   `json:"per_page"`
}
