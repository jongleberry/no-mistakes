package app

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func AttachGrouped(r chi.Router) {
	r.Get("/grouped", list)
}

func list(w http.ResponseWriter, r *http.Request) {}
