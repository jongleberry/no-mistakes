package client

import "net/http"

func FetchNote() {
	_, _ = http.NewRequest("*", "/api/notes/one.md", nil)
}
