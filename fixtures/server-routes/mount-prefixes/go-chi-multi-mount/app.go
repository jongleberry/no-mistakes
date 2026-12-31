package app

import (
	"net/http"

	"example.com/chimultimount/sub"
	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router, dynPrefix string) {
	shared := chi.NewRouter()
	r.Mount("/a", shared)
	r.Mount("/b", shared)
	shared.Get("/ping", list)
	shared.With(mw).Post("/events", list)
	shared.Route("/sub", func(sr chi.Router) {
		sr.Get("/leaf", list)
	})
	attachLocal(shared)
	sub.Attach(shared)

	mid := chi.NewRouter()
	r.Mount("/m1", mid)
	mid.Get("/step", list)
	r.Mount("/m2", mid)
	mid.Get("/final", list)

	mixed := chi.NewRouter()
	r.Mount("/ok", mixed)
	r.Mount(dynPrefix, mixed)
	mixed.Get("/status", list)

	single := chi.NewRouter()
	r.Mount("/first", single)
	single = chi.NewRouter()
	r.Mount("/second", single)
	single.Get("/only", list)
}

func attachLocal(r chi.Router) {
	r.Get("/helper", list)
}

func mw(next http.Handler) http.Handler           { return next }
func list(w http.ResponseWriter, r *http.Request) {}
