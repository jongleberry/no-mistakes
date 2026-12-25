package till

import "net/http"

// Pay calls the till.
func Pay() (*http.Response, error) {
	return http.Get("/api/pay")
}
