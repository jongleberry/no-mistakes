package widget

import "testing"

func TestOrder(t *testing.T) {
	x := Compute()
	Compute := func() int { return 0 }
	if x+Compute() != 4 {
		t.Fatal("order")
	}
}
