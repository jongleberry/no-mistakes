package price

import "testing"

func TestTotal(t *testing.T) {
	if Total(2) != 4 {
		t.Fatal("wrong total")
	}
}
