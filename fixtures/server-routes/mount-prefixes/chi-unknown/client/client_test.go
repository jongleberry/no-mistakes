package client

import (
	"net/http"
	"testing"
)

func TestClients(t *testing.T) {
	http.Get("http://localhost/users")
	http.Get("http://localhost/hidden")
}
