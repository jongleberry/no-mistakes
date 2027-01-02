package api

import "net/http"

func NewMux() *http.ServeMux {
	m := http.NewServeMux()
	m.HandleFunc("GET /items", list)
	return m
}

func list(w http.ResponseWriter, r *http.Request) {}
