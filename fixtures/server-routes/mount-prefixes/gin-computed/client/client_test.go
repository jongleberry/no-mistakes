package client

import (
	"net/http"
	"testing"
)

func TestBins(t *testing.T) {
	http.Get("http://example.test/v1/bins")
}
