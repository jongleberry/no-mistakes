package routes

import (
	"demo/relay/ledger"
	"net/http"
)

func handleLedger(w http.ResponseWriter, r *http.Request) {
	_ = ledger.Sum(10)
	w.WriteHeader(http.StatusOK)
}

func RegisterLedger() {
	http.HandleFunc("/api/ledger", handleLedger)
}
