package coupon

import "testing"

func TestCount(t *testing.T) {
	if count() != 1 {
		t.Fatal("wrong count")
	}
}
