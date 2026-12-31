package app

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func Register(root chi.Router, h http.HandlerFunc) {
	a := chi.NewRouter()
	b := chi.NewRouter()
	root.Mount("/a", a)
	a.Mount("/b", b)

	a = chi.NewRouter()
	root.Mount("/new", a)
	b.Mount("/back", a)
	a.Get("/late", h)
}

func RegisterShadowCycle(root chi.Router, h http.HandlerFunc, cond bool) {
	a := chi.NewRouter()
	b := chi.NewRouter()
	root.Mount("/sa", a)
	a.Mount("/sb", b)
	if cond {
		a := chi.NewRouter()
		root.Mount("/snew", a)
		b.Mount("/sback", a)
		a.Get("/slate", h)
	}
}
