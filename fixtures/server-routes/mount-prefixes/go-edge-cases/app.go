package app

import (
	"net/http"

	"github.com/go-chi/chi/v5"
	"github.com/gofiber/fiber/v2"
	"github.com/gorilla/mux"
)

func Register(
	r chi.Router,
	f *fiber.App,
	g *mux.Router,
	prefix string,
	dynMethod string,
	dynPath string,
	notRouter http.Handler,
) {
	r.Method(dynMethod, "/dyn-method", list)
	r.MethodFunc(http.MethodGet, "/m/get", list)
	r.MethodFunc(http.MethodPost, "/m/post", list)
	r.MethodFunc(http.MethodPut, "/m/put", list)
	r.MethodFunc(http.MethodPatch, "/m/patch", list)
	r.MethodFunc(http.MethodHead, "/m/head", list)
	r.MethodFunc(http.MethodOptions, "/m/options", list)
	r.MethodFunc(http.MethodConnect, "/m/connect", list)
	r.MethodFunc(http.MethodTrace, "/m/trace", list)
	r.MethodFunc(http.MethodGet, dynPath, list)

	localSub := chi.NewRouter()
	localSub.Get("/local-sub", list)
	r.Mount(prefix, localSub)
	r.Mount("/expr", getRouters()[0])
	r.Mount("/bad", notRouter)
	late := chi.NewRouter()
	r.Mount("/late", late)
	late.Get("/after", list)

	dynFiber := f.Group(prefix)
	dynFiber.Get("", list)

	dynMux := g.PathPrefix(prefix).Subrouter()
	dynMux.HandleFunc("/tainted-mux", list)
	dynMux.HandleFunc("/tainted-methods", list).Methods()
}

func getRouters() []chi.Router { return nil }

func list(w http.ResponseWriter, r *http.Request) {}
