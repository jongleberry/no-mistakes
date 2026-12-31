package sub

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func AttachBetween(r chi.Router) {
	r.Get("/ext", list)
}

func AttachRouteBetween(r chi.Router) {
	r.Get("/ext-route", list)
}

func list(w http.ResponseWriter, r *http.Request) {}
