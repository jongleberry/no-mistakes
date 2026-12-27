package web

import "store"

func len(id string) int {
	return store.Query(id)
}

var cap = len

const defaultTimeout = 10
var ErrMissing = store.Missing
type User struct{}

func excluded(ids []int) {
	for _, id := range ids {
		store.Query(id)
	}
}

func value() {}
