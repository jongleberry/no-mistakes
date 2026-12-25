package cart

import "testing"

func TestTotal(t *testing.T) {
	if Total() != 1 {
		t.Fatal("wrong total")
	}
}
