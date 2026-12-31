package app

import (
	"net/http"

	"example.com/nethttpstrip/api"
)

func Register(prefix string) {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /health", list)
	sub := http.NewServeMux()
	sub.HandleFunc("GET /ping", list)
	mux.Handle("/local/", http.StripPrefix("/local", sub))
	mux.Handle("/v1/", http.StripPrefix("/v1", api.NewMux()))
	mux.Handle("/static/", http.StripPrefix("/static", http.FileServer(http.Dir("."))))
	mux.Handle(prefix, http.StripPrefix(prefix, api.NewMux()))
}

func list(w http.ResponseWriter, r *http.Request) {}
