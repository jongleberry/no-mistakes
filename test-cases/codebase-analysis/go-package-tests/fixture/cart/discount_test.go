package cart

import "testing"

func TestDiscount(t *testing.T) {
	if discount(100) != 10 {
		t.Fatal("wrong discount")
	}
}
