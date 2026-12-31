package other

import "testing"

func TestOk(t *testing.T) {
	if !Ok() {
		t.Fatal("bad")
	}
}
