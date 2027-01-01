package api

import "testing"

func TestCall(t *testing.T) {
	if Call() != 1 {
		t.Fatal("unexpected call")
	}
}
