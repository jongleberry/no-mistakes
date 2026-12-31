package app

import (
	"net/http"

	"example.com/chinestedmountbetween/sub"
	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router, dynPrefix string) {
	shared := chi.NewRouter()
	r.Mount("/a", shared)

	localChild := chi.NewRouter()
	localChild.Get("/before", list)
	shared.Mount("/local", localChild)
	localChild.Get("/after", list)

	shared.Mount("/same-file", sameFileFactory())
	shared.Mount("/cross-file", sub.NewRouter())

	savedCross := sub.NewSavedRouter()
	shared.Mount("/cross-saved", savedCross)

	r.Mount("/b", shared)

	dynFirst := chi.NewRouter()
	r.Mount(dynPrefix, dynFirst)
	dynChild := chi.NewRouter()
	dynChild.Get("/dyn-x", list)
	dynFirst.Mount("/sub", dynChild)
	r.Mount("/ok", dynFirst)
}

func sameFileFactory() chi.Router {
	r := chi.NewRouter()
	r.Get("/same", list)
	return r
}

func list(w http.ResponseWriter, r *http.Request) {}
