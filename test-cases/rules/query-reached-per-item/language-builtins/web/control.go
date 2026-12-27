package web

import (
	output "fmt"
	"strings"
	"database/sql"
	"net/http"
	other "example.org/strings"
)

func check(ids []string) {
	for _, id := range ids {
		output.Errorf("%s", id)
		strings.TrimSpace(id)
		_ = len(id)
		sql.Open("db", id)
		http.Get(id)
		other.TrimSpace(id)
	}
}

func shadow(ids []string, append func(string), output interface{ Sprint(string) string }) {
	for _, id := range ids {
		append(id)
		output.Sprint(id)
	}
}
