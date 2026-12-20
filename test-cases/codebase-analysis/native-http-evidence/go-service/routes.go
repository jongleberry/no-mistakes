package goservice

import (
	"net/http"
	routing "example.invalid/routing"
	web "github.com/gorilla/mux"

	"github.com/go-chi/chi/v5"
)

func handleCreateOrder(w http.ResponseWriter, r *http.Request) {}
func handleListOrders(w http.ResponseWriter, r *http.Request) {}
func handleMounted(w http.ResponseWriter, r *http.Request) {}

func registerOrders(r chi.Router) {
	r.Post("/orders", handleCreateOrder)
}

func SeparateRoutes() {
	sub := chi.NewRouter()
	sub.Get("/separate", handleMounted)
}

type Server struct { router *http.ServeMux }

func (s Server) Register() {
	s.router.HandleFunc("POST /wrapped", withAuth(handleCreateOrder))
}

func SetupRoutes(dynamicPrefix string) {
	mux := http.NewServeMux()
	mux.HandleFunc("POST /api/v1/orders", handleCreateOrder)

	r := chi.NewRouter()
	r.Route("/api/v1", func(api chi.Router) {
		registerOrders(api)
		api.Get("/orders", handleListOrders)
	})
	sub := chi.NewRouter()
	sub.Get("/ping", handleMounted)
	r.Mount("/internal", sub)
	sub.Get("/late", handleMounted)

	r.Group(func(g chi.Router) {
		g.Get(dynamicPrefix+"/ignored", handleListOrders)
	})
	fake := &CustomClient{}
	fake.Get("/ignored-fake", handleListOrders)
}

func constructors() {
	fake := routing.NewRouter()
	fake.Get("/unrelated", handleListOrders)
	actual := web.NewRouter()
	actual.HandleFunc("/recognized", handleListOrders)
}
