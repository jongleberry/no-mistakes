package sub

import "testing"

func TestSub(t *testing.T) {
	if Value() != 2 {
		t.Fatal("unexpected sub value")
	}
}
