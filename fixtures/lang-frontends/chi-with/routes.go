package shop

import (
	"github.com/go-chi/chi/v5"
	"net/http"
)

func Register(r chi.Router) {
	r.Route("/cart", func(sub chi.Router) {
		sub.With(trace).Get("/lines", List)
	})
}

func trace(next http.Handler) http.Handler        { return next }
func List(w http.ResponseWriter, _ *http.Request) { w.WriteHeader(204) }

type Store interface {
	With(func(http.Handler) http.Handler) Store
	Get(string, http.HandlerFunc)
}

func Read(r Store) {
	r.With(trace).Get("/cache", List)
}
