package routes

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func MakeCallback() func(chi.Router) {
	return func(r chi.Router) {
		r.Get("/items", list)
	}
}

func Attach(r chi.Router) {
	r.Get("/known", list)
}

func list(w http.ResponseWriter, r *http.Request) {}
