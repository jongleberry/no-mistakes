package res

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

type Resource struct{}

func (Resource) Routes() chi.Router {
	r := chi.NewRouter()
	r.Get("/entries", list)
	return r
}

func list(w http.ResponseWriter, r *http.Request) {}
