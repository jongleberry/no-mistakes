package app

import (
	"net/http"

	"example.com/chisubrouters/admin"
	"example.com/chisubrouters/res"
	"example.com/chisubrouters/sub"
	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router) {
	r.Route("/api", func(r chi.Router) {
		r.Group(func(r chi.Router) {
			r.Get("/private", list)
		})
		r.Group(AttachGrouped)
	})
	r.Route("/v1", func(r chi.Router) {
		sub.Attach(r)
	})
	r.Route("/v2", sub.Attach)
	r.Mount("/admin", admin.NewRouter())
	ops := admin.NewRouter()
	r.Mount("/ops", ops)
	r.Mount("/res", res.Resource{}.Routes())
	h := &res.Resource{}
	r.Mount("/res2", h.Routes())
	shared := chi.NewRouter()
	shared.Get("/ping", list)
	r.Route("/a", func(r chi.Router) {
		r.Mount("/s", shared)
	})
	r.Mount("/b", shared)
	(/* comment */ shared.With(trace)).Get("/commented", list)
	r.Method("POST", "/jobs", http.HandlerFunc(list))
	r.MethodFunc(http.MethodDelete, "/jobs", list)
	r.Mount("/static", http.FileServer(http.Dir(".")))
}

func trace(next http.Handler) http.Handler { return next }
