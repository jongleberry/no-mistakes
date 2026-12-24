package coupon

import "testing"

func TestDiscount(t *testing.T) {
	if discount(sample) != 5 {
		t.Fatal("wrong coupon")
	}
}
