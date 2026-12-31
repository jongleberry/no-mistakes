//go:build linux

package ambig

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func NewRouter() chi.Router {
	r := chi.NewRouter()
	r.Get("/linux", list)
	return r
}

func list(w http.ResponseWriter, r *http.Request) {}
