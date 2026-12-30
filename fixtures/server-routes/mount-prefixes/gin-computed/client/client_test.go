package client

import (
	"net/http"
	"testing"
)

func TestBins(t *testing.T) {
	http.Get("http://localhost/v1/bins")
}
