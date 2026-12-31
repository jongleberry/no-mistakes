package app

import (
	"net/http"
	routing "example.invalid/routing"

	"github.com/go-chi/chi/v5"
	"github.com/gorilla/mux"
)

type Options struct{}
type Volume struct{}

func openVolume() *Volume { return &Volume{} }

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
	v := openVolume()
	v.Mount("/vol", Options{})
	v.Route("/vol", func(int) {})
	v.Group("/vol").Get("/ignored", noop)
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

func MuxRoutes() http.Handler {
	m := newMux()
	m.Handle("/v1/", http.StripPrefix("/v1", subMux()))
	return m
}

func newGorilla() *mux.Router {
	return mux.NewRouter()
}

func GorillaRoutes() http.Handler {
	g := newGorilla()
	g.HandleFunc("/items", items).Methods("GET", "POST")
	g.PathPrefix("/api").Subrouter().HandleFunc("/bins", bins).Methods("GET")
	return g
}

func newDynamicRouter(prefix string) *mux.Router {
	r := mux.NewRouter()
	return r.PathPrefix(prefix).Subrouter()
}

func DynamicRoutes(prefix string) http.Handler {
	d := newDynamicRouter(prefix)
	d.HandleFunc("/dyn", dyn).Methods("GET")
	return d
}

func newRouterErr() (chi.Router, error) {
	var r = newRouter()
	return r, nil
}

func TupleRoutes() http.Handler {
	r2, _ := newRouterErr()
	r2.Get("/err-ok", health)
	return r2
}

func condRouter(flag bool) *mux.Router {
	r := mux.NewRouter()
	if flag {
		r = r.PathPrefix("/x").Subrouter()
	}
	return r
}

func CondRoutes(flag bool) http.Handler {
	c := condRouter(flag)
	c.HandleFunc("/cond", dyn).Methods("GET")
	return c
}

func UnknownPkgRoutes() {
	fake := routing.NewRouter()
	fake.Get("/unrelated", health)
	fake.Route("/unrelated-group", func(r chi.Router) { r.Get("/nested", health) })
	fake.Mount("/unrelated-mount", Options{})
	custom := chi.CustomRouter()
	custom.Get("/chi-custom", health)
}

func mw(next http.Handler) http.Handler        { return next }
func health(http.ResponseWriter, *http.Request) {}
func show(http.ResponseWriter, *http.Request)   {}
func priv(http.ResponseWriter, *http.Request)   {}
func jobs(http.ResponseWriter, *http.Request)   {}
func audit(http.ResponseWriter, *http.Request)  {}
func ping(http.ResponseWriter, *http.Request)   {}
func items(http.ResponseWriter, *http.Request)  {}
func bins(http.ResponseWriter, *http.Request)   {}
func dyn(http.ResponseWriter, *http.Request)    {}
func noop(int)                                  {}
