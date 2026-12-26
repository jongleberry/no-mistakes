// café
package routes

import (
	"demo/shop/money"
	"net/http"
)

func handleLatin1(w http.ResponseWriter, r *http.Request) {
	_, _ = w.Write([]byte(money.Format(100)))
}

func RegisterLatin1() {
	http.HandleFunc("/api/latin1", handleLatin1)
}
