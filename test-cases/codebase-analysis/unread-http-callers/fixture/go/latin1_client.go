package till

import "net/http"

// Refund calls the café till.
func Refund() (*http.Response, error) {
	return http.Get("/api/pay")
}
