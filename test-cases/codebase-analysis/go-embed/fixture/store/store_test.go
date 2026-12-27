package store

import (
	_ "embed"
	"testing"
)

//go:embed "wanted result.txt"
var want string

func TestGet(t *testing.T) {
	if Get() != want {
		t.Fatal()
	}
}
