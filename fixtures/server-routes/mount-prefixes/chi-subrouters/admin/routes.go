package admin

import (
	"net/http"

	"example.com/chisubrouters/nested"
	"github.com/go-chi/chi/v5"
)

func NewRouter() chi.Router {
	r := chi.NewRouter()
	r.Get("/users", list)
	r.Mount("/nested", nested.NewRouter())
	return r
}

func list(w http.ResponseWriter, r *http.Request) {}
