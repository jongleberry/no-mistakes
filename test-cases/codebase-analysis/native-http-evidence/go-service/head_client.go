package goservice

import "net/http"

func ProbeNetHttpGet() {
	_, _ = http.Head("/api/v1/net-head")
}
