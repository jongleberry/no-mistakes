package app

import (
	"net/http"

	"example.com/chiunknown/admin"
	"example.com/chiunknown/ambig"
	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router, prefix string, cb func(chi.Router)) {
	r.Mount(prefix, admin.NewRouter())
	r.Route(prefix, func(r chi.Router) {
		r.Get("/hidden", list)
	})
	r.Route("/v1", cb)
	r.Mount("/v1", dynamicRouter())
	r.Mount("/ambig", ambig.NewRouter())
}

func dynamicRouter() chi.Router {
	return nil
}

func list(w http.ResponseWriter, r *http.Request) {}
