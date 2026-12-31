package app

import (
	"net/http"

	"example.com/chimultimountbetween/sub"
	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router, dynPrefix string) {
	shared := chi.NewRouter()
	r.Mount("/a", shared)
	shared.Route("/sub", func(sr chi.Router) {
		sr.Get("/leaf", list)
		sr.Route("/deep", func(dr chi.Router) {
			dr.Get("/item", list)
		})
		sr.Group(func(g chi.Router) {
			g.Get("/nested-group", list)
		})
	})
	shared.Group(func(g chi.Router) {
		g.Get("/grouped", list)
	})
	attachLocal(shared)
	shared.Route("/local-cb", attachLocal)
	sub.AttachBetween(shared)
	shared.Route("/ext-cb", sub.AttachRouteBetween)
	r.Mount("/b", shared)

	pre := chi.NewRouter()
	sub.AttachBetween(pre)
	r.Mount("/pre", pre)

	tri := chi.NewRouter()
	r.Mount("/p1", tri)
	r.Mount("/p2", tri)
	v := tri.With(mw)
	v.Get("/aliased", list)
	r.Mount("/p3", tri)

	dynAfter := chi.NewRouter()
	dynAfter.Get("/status", list)
	r.Mount("/ok", dynAfter)
	r.Mount(dynPrefix, dynAfter)

	var withReassign chi.Router = chi.NewRouter()
	withReassign.Get("/kept", list)
	r.Mount("/w1", withReassign)
	withReassign = withReassign.With(mw)
	withReassign.Get("/after-with", list)
	r.Mount("/w2", withReassign)
}

func attachLocal(r chi.Router) {
	r.Get("/helper", list)
}

func mw(next http.Handler) http.Handler           { return next }
func list(w http.ResponseWriter, r *http.Request) {}
