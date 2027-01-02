package app

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router) {
	sub := chi.NewRouter()
	sub.Get("/caller", list)
	r.Mount("/c1", sub)
	r.Mount("/api", factory())
	r.Mount("/c2", sub)
}

func factory() chi.Router {
	root := chi.NewRouter()
	sub := chi.NewRouter()
	root.Mount("/", sub)
	sub.Get("/x", list)
	root.Mount("/b", sub)
	return root
}

func list(w http.ResponseWriter, r *http.Request) {}
