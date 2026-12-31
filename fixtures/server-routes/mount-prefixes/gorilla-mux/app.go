package app

import (
	"net/http"

	"example.com/gorillamux/sub"
	"github.com/gorilla/mux"
)

func Register(prefix string) {
	r := mux.NewRouter()
	r.HandleFunc("/health", list).Methods("GET")
	r.HandleFunc("/items", list).Methods("GET", "POST")
	api := r.PathPrefix("/api").Subrouter()
	api.HandleFunc("/bins", list).Methods("GET")
	sub.Attach(r.PathPrefix("/v1").Subrouter())
	dyn := r.PathPrefix(prefix).Subrouter()
	dyn.HandleFunc("/dyn", list).Methods("GET")
}

func list(w http.ResponseWriter, r *http.Request) {}
