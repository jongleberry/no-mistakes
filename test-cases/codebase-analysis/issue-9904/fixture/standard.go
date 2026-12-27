package app

import "net/http"

func Standard() {
	http.HandleFunc("/x", func(w http.ResponseWriter, r *http.Request) {})
}
