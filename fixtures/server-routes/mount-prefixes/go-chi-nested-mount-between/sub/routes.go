package sub

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func NewRouter() chi.Router {
	r := chi.NewRouter()
	r.Get("/factory", list)
	return r
}

func NewSavedRouter() chi.Router {
	r := chi.NewRouter()
	r.Get("/saved-factory", list)
	return r
}

func list(w http.ResponseWriter, r *http.Request) {}
