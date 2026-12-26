package price

import "testing"

func TestAmount(t *testing.T) {
	if Amount() != 2 {
		t.Fatal("wrong value")
	}
}
