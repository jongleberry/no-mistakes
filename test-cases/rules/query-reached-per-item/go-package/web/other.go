package web

import "store"

func len(id string) int {
	return store.Query(id)
}

var cap = len
