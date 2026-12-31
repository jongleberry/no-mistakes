package admin

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func NewRouter() (r chi.Router) {
	r = chi.NewRouter()
	r.Get("/users", list)
	return
}

func NewRouterWithErr() (r chi.Router, err error) {
	r = chi.NewRouter()
	r.Get("/roles", list)
	return
}

func NewDynamic(build func() chi.Router) (r chi.Router) {
	r = build()
	return
}

func list(w http.ResponseWriter, r *http.Request) {}
