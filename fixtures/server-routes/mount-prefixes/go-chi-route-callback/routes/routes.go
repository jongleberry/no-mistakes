package routes

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

var Callback = func(r chi.Router) {
	r.Get("/pkg-var", list)
}

func MakeCallback() func(chi.Router) {
	return func(r chi.Router) {
		r.Get("/items", list)
	}
}

func Attach(r chi.Router) {
	r.Get("/known", list)
}

func GroupAttach(r chi.Router) {
	r.Get("/group-named", list)
}

func list(w http.ResponseWriter, r *http.Request) {}
