package client

import "net/http"

func LoadUsers() (*http.Response, error) {
	return http.Get("http://localhost:3000/api/users")
}
