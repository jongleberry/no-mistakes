package orders

import "net/http"

func Register() {
	http.HandleFunc("/orders", List)
}

func List(w http.ResponseWriter, r *http.Request) {
	w.WriteHeader(http.StatusOK)
}
