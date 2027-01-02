package client

import "net/http"

func CheckReview() {
	_, _ = http.NewRequest("HEAD", "/review/one", nil)
}

func CheckExact() {
	_, _ = http.NewRequest("HEAD", "/exact/one", nil)
}
