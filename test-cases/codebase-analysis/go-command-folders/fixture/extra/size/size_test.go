package size

import "testing"

func TestWidth(t *testing.T) {
	if Width() != 5 {
		t.Fatal("wrong value")
	}
}
