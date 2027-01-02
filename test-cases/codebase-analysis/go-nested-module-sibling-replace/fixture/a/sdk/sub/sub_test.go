package sub

import "testing"

func TestSub(t *testing.T) {
	if Value() != 1 {
		t.Fatal("unexpected sub value")
	}
}
