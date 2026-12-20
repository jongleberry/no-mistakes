package goservice

import "net/http"

func handleAltOrder(w http.ResponseWriter, r *http.Request) {}

func SetupConflictingRoutes() {
	mux := http.NewServeMux()
	mux.HandleFunc("POST /api/v1/orders", handleAltOrder)
}
