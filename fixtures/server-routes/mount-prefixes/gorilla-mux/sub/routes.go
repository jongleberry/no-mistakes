package sub

import (
	"net/http"

	"github.com/gorilla/mux"
)

func Attach(r *mux.Router) {
	r.PathPrefix("/shop").Subrouter().HandleFunc("/bins", list).Methods("GET")
}

func list(w http.ResponseWriter, r *http.Request) {}
