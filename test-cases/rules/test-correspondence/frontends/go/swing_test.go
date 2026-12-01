package widget

import "testing"

func TestSwing(t *testing.T) {
	switch swing := 0; swing {
	case 0:
	}
	if swing() != 1 {
		t.Fatal("swing")
	}
}
