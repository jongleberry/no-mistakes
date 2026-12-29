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

func Mount(r chi.Router) {
	sub := chi.NewRouter()
	sub.With(trace).Get("/items", List)
	sub.With(trace).Handle("/all", http.HandlerFunc(List))
	sub.With(trace).HandleFunc("/detail", List)
	sub.With(trace).With(trace).Get("/chain", List)
	(sub.With(trace)).With(trace).Get("/wrapped", List)
	api := sub.With(trace)
	api.Get("/assigned", List)
	child := chi.NewRouter()
	child.Get("/status", List)
	sub.With(trace).Mount("/nested", child)
	r.Mount("/shop", sub)
	standalone := chi.NewRouter().With(trace)
	standalone.Get("/ping", List)
	r.Mount("/service", standalone)
}
