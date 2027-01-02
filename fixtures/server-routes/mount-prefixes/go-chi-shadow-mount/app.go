package app

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router, cond bool) {
	shared := chi.NewRouter()
	shared.Get("/outer", list)
	r.Mount("/a", shared)

	if cond {
		shared := chi.NewRouter()
		shared.Get("/shadow-short", list)
		r.Mount("/in-short", shared)
	}
	if cond {
		var shared = chi.NewRouter()
		shared.Get("/shadow-var", list)
		r.Mount("/in-var", shared)
	}
	if cond {
		shared = shared.With(mw)
		shared.Get("/outer-in-if", list)
	}
	r.Route("/other", func(shared chi.Router) {
		shared.Get("/closure-shadow", list)
	})
	unrelated := chi.NewRouter()
	r.Mount("/unrelated", unrelated)
	attachShadowParam(unrelated)

	r.Mount("/b", shared)
}

func attachShadowParam(shared chi.Router) {
	shared.Get("/param-shadow", list)
}

func mw(next http.Handler) http.Handler           { return next }
func list(w http.ResponseWriter, r *http.Request) {}
