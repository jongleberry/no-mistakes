package shop

import "testing"

func TestPrice(t *testing.T) {
	if Price() != 7 {
		t.Fatal("price")
	}
}
