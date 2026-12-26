package cart

import "testing"

func TestTotal(t *testing.T) {
	if Total() != 2 {
		t.Fatal("wrong value")
	}
}
