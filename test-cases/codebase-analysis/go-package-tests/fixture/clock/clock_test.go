package clock

import "testing"

func TestNow(t *testing.T) {
	if Now() == 0 {
		t.Fatal("stopped")
	}
}
