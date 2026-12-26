package clock

import "testing"

func TestTicks(t *testing.T) {
	if Ticks() != 1 {
		t.Fatal("wrong value")
	}
}
