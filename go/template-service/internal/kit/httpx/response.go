// Package httpx holds the HTTP conventions shared by every Bluchain service:
// the response envelope, error mapping, request decoding, pagination and
// API-key auth.
package httpx

import (
	"encoding/json"
	"log/slog"
	"net/http"
)

// Envelope is the response body every endpoint returns:
// {"success": bool, "data"?: T, "error"?: string}. Empty fields are omitted.
type Envelope struct {
	Success bool   `json:"success"`
	Data    any    `json:"data,omitempty"`
	Error   string `json:"error,omitempty"`
}

// Paginated is the standard list shape, returned inside Envelope.Data.
type Paginated[T any] struct {
	Items   []T   `json:"items"`
	Total   int64 `json:"total"`
	Page    int   `json:"page"`
	PerPage int   `json:"per_page"`
}

// WriteJSON writes v as JSON with the given status.
func WriteJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	if err := json.NewEncoder(w).Encode(v); err != nil {
		slog.Debug("writing response failed", "error", err)
	}
}

// OK writes {"success": true, "data": data}.
func OK(w http.ResponseWriter, status int, data any) {
	WriteJSON(w, status, Envelope{Success: true, Data: data})
}

// Fail writes {"success": false, "error": message}.
func Fail(w http.ResponseWriter, status int, message string) {
	WriteJSON(w, status, Envelope{Success: false, Error: message})
}
