package goservice

import "net/http"

func WrongVerbCalls() {
	_, _ = http.NewRequest("DELETE", "/api/v1/orders", nil)
	_, _ = http.Get("/tunnel")
	_, _ = http.Get("/trace")
	_, _ = http.Head("/api/v1/chi-get-only")
}
