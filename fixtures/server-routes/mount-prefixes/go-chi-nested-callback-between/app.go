package app

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router) {
	shared := chi.NewRouter()
	r.Mount("/a", shared)

	shared.Route("/r", func(r chi.Router) {
		r.Group(func(r chi.Router) {
			r.Get("/in-group", list)
		})
		r.Get("/after-group", list)
	})
	shared.Group(func(r chi.Router) {
		r.Route("/g", func(r chi.Router) {
			r.Get("/in-route", list)
		})
		r.Get("/after-route", list)
	})
	attachWithNested(shared)

	r.Mount("/b", shared)
}

func attachWithNested(r chi.Router) {
	r.Group(func(r chi.Router) {
		r.Get("/helper-in-group", list)
	})
	r.Get("/helper-after-group", list)
}

func list(w http.ResponseWriter, r *http.Request) {}
