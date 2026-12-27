package main

import (
	_ "embed"
	"testing"
)

//go:embed assets/want.txt
var want string

func TestGreeting(t *testing.T) {
	if greeting() != want {
		t.Fatal("wrong greeting")
	}
}
