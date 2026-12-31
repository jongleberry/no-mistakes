package app

import "net/http"

func MuxRoutes() http.Handler {
	m := newMux()
	m.Handle("/v1/", http.StripPrefix("/v1", subMux()))
	m.HandleFunc("GET /net", netHandler)
	v := extVolume()
	v.Mount("/disk", nil)
	return m
}

func netHandler(http.ResponseWriter, *http.Request) {}
