package allowed

import "testing"

func TestOk(t *testing.T) {
	if !ok() {
		t.Fatal("expected ok")
	}
}
