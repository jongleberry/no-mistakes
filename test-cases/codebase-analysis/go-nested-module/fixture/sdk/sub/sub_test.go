package sub

import "testing"

func TestName(t *testing.T) {
	if Name() != "sdk" {
		t.Fatal("bad")
	}
}
