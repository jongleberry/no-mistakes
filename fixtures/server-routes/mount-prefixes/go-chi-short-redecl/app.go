package app

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func RegisterReplaced(r chi.Router) {
	shared := chi.NewRouter()
	shared.Get("/old", list)
	r.Mount("/a", shared)

	shared, n := chi.NewRouter(), 1
	_ = n
	shared.Get("/fresh", list)
	r.Mount("/b", shared)
}

func RegisterWithSameRouter(r chi.Router) {
	kept := chi.NewRouter()
	kept.Get("/before", list)
	r.Mount("/c", kept)

	kept, n := kept.With(mw), 1
	_ = n
	kept.Get("/after", list)
	r.Mount("/d", kept)
}

func mw(next http.Handler) http.Handler           { return next }
func list(w http.ResponseWriter, r *http.Request) {}
