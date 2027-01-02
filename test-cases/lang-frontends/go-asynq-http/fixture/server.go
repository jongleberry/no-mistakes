package asynqhttp

import "net/http"

func RegisterHealth(mux *http.ServeMux) {
	mux.HandleFunc("GET /health", func(w http.ResponseWriter, r *http.Request) {})
	mux.HandleFunc("GET example.com/health", func(w http.ResponseWriter, r *http.Request) {})
	mux.HandleFunc("example.com/health", func(w http.ResponseWriter, r *http.Request) {})
}
