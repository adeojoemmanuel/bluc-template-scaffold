package items

import (
	"net/http"
	"strings"
	"unicode/utf8"

	"github.com/google/uuid"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/httpx"
)

// Routes registers the items API on mux. auth wraps every route (see
// app.NewHandler, which passes the API-key check).
func Routes(mux *http.ServeMux, svc *Service, auth func(http.Handler) http.Handler) {
	mux.Handle("POST /api/v1/items", auth(httpx.Handle(createHandler(svc))))
	mux.Handle("GET /api/v1/items", auth(httpx.Handle(listHandler(svc))))
	mux.Handle("GET /api/v1/items/{id}", auth(httpx.Handle(getHandler(svc))))
}

type createRequest struct {
	Name        string  `json:"name"`
	Description *string `json:"description"`
}

func (r *createRequest) validate() error {
	r.Name = strings.TrimSpace(r.Name)
	switch {
	case r.Name == "":
		return httpx.BadRequest("name must not be empty")
	case utf8.RuneCountInString(r.Name) > 200:
		return httpx.BadRequest("name must be at most 200 characters")
	case r.Description != nil && utf8.RuneCountInString(*r.Description) > 2000:
		return httpx.BadRequest("description must be at most 2000 characters")
	}
	return nil
}

func createHandler(svc *Service) httpx.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) error {
		var req createRequest
		if err := httpx.DecodeJSON(w, r, &req); err != nil {
			return err
		}
		if err := req.validate(); err != nil {
			return err
		}
		item, err := svc.Create(r.Context(), req.Name, req.Description)
		if err != nil {
			return err
		}
		httpx.OK(w, http.StatusCreated, item)
		return nil
	}
}

func listHandler(svc *Service) httpx.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) error {
		paging, err := httpx.ParsePaging(r)
		if err != nil {
			return err
		}
		page, err := svc.List(r.Context(), paging)
		if err != nil {
			return err
		}
		httpx.OK(w, http.StatusOK, page)
		return nil
	}
}

func getHandler(svc *Service) httpx.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) error {
		id, err := uuid.Parse(r.PathValue("id"))
		if err != nil {
			return httpx.BadRequest("id must be a UUID")
		}
		item, err := svc.Get(r.Context(), id)
		if err != nil {
			return err
		}
		httpx.OK(w, http.StatusOK, item)
		return nil
	}
}
