package app

import (
	"net/http"

	"github.com/go-chi/chi/v5"
	"github.com/gorilla/mux"
)

func Routes() http.Handler {
	r := newRouter()
	r.Get("/health", health)
	r.Route("/users", func(r chi.Router) {
		r.Get("/{id}", show)
	})
	r.Group(func(r chi.Router) {
		r.Get("/private", priv)
	})
	r.Method(http.MethodPost, "/jobs", http.HandlerFunc(jobs))
	r.Mount("/admin", adminRouter())
	localSub := chi.NewRouter()
	localSub.Get("/local", show)
	r.Mount("/sub", localSub)
	return r
}

func GorillaRoutes() http.Handler {
	g := newGorilla()
	g.HandleFunc("/items", items).Methods("GET", "POST")
	g.PathPrefix("/api").Subrouter().HandleFunc("/bins", bins).Methods("GET")
	return g
}

var _ = mux.NewRouter

func health(http.ResponseWriter, *http.Request) {}
func show(http.ResponseWriter, *http.Request)   {}
func priv(http.ResponseWriter, *http.Request)   {}
func jobs(http.ResponseWriter, *http.Request)   {}
func items(http.ResponseWriter, *http.Request)  {}
func bins(http.ResponseWriter, *http.Request)   {}
