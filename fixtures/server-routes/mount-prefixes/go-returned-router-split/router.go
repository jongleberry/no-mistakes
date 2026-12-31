package app

import (
	"net/http"

	"github.com/go-chi/chi/v5"
	"github.com/gorilla/mux"
)

func newRouter() chi.Router {
	r := chi.NewRouter()
	r.Use(mw)
	return r
}

func adminRouter() chi.Router {
	r := chi.NewRouter()
	r.Get("/audit", audit)
	return r
}

func newMux() *http.ServeMux {
	return http.NewServeMux()
}

func subMux() *http.ServeMux {
	m := http.NewServeMux()
	m.HandleFunc("GET /ping", ping)
	return m
}

func newGorilla() *mux.Router {
	return mux.NewRouter()
}

func mw(next http.Handler) http.Handler        { return next }
func audit(http.ResponseWriter, *http.Request) {}
func ping(http.ResponseWriter, *http.Request)  {}
