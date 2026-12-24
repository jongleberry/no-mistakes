package api

import "testing"

func TestHandle(t *testing.T) {
	if Handle() != 1 {
		t.Fatal("wrong handle")
	}
}
