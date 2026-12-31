package app

import (
	"net/http"

	"github.com/gorilla/mux"
)

func Register(method string, extra []string) {
	r := mux.NewRouter()
	r.HandleFunc("/items", list).Methods("GET", method)
	r.HandleFunc("/variadic", list).Methods(extra...)
	api := r.PathPrefix("/api").Subrouter()
	api.HandleFunc("/mixed", list).Methods(http.MethodPost, method)
	r.HandleFunc("/exact", list).Methods("GET", http.MethodPost)
}

func list(w http.ResponseWriter, r *http.Request) {}
