//go:build darwin

package ambig

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func NewRouter() chi.Router {
	r := chi.NewRouter()
	r.Get("/darwin", list)
	return r
}

func list(w http.ResponseWriter, r *http.Request) {}
