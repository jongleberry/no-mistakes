package store

import "testing"

func TestStore(t *testing.T) {
	if Value() != 1 {
		t.Fatal("bad")
	}
}
