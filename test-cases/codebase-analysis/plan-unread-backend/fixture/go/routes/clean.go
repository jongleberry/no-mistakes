package routes

import (
	"demo/shop/money"
	"net/http"
)

func handleClean(w http.ResponseWriter, r *http.Request) {
	_, _ = w.Write([]byte(money.Format(100)))
}

func RegisterClean() {
	http.HandleFunc("/api/clean", handleClean)
}
