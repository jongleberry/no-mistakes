package nested

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func NewRouter() chi.Router {
	r := chi.NewRouter()
	r.Get("/audit", list)
	return r
}

func list(w http.ResponseWriter, r *http.Request) {}
