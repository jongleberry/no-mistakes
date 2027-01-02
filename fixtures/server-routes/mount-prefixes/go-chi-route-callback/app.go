package app

import (
	"net/http"

	"example.com/chiroutecallback/routes"
	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router, cbs []func(chi.Router), cb func(chi.Router)) {
	r.Route("/api", routes.MakeCallback())
	r.Route("/indexed", cbs[0])
	r.Group(routes.MakeCallback())
	r.Group(cb)
	localCb := func(r chi.Router) {
		r.Get("/local-var", list)
	}
	r.Group(localCb)
	r.Group(routes.Callback)

	r.Route("/direct", func(r chi.Router) {
		r.Get("/ok", list)
	})
	r.Route("/named", routes.Attach)
	r.Route("/empty", nil)
	r.Group(localGroupAttach)
	r.Group(routes.GroupAttach)
}

func localGroupAttach(r chi.Router) {
	r.Get("/group-local", list)
}

func list(w http.ResponseWriter, r *http.Request) {}
