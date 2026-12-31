package sub

import (
	"net/http"

	"github.com/go-chi/chi/v5"
)

func Attach(r chi.Router) {
	r.Get("/items", list)
}

func list(w http.ResponseWriter, r *http.Request) {}
