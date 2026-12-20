package goservice

import (
	"context"
	"net/http"
)

func CallAPIs() {
	_, _ = http.NewRequest(http.MethodPost, "/api/v1/orders", nil)
	_, _ = http.NewRequestWithContext(context.Background(), "GET", "/internal/ping", nil)
	_, _ = http.NewRequest("DELETE", "/api/v1/orders", nil)
	_, _ = http.Get("https://example.invalid/api/v1/orders")
}

func Submit() { http.PostForm("/wrapped", nil) }
