package src

import "testing"

func TestPrice(t *testing.T) {
	if Price() != 1 {
		t.Fatal("bad price")
	}
}
