package widget

import "testing"

func TestAlias(t *testing.T) {
	var value ready
	if value {
		t.Fatal("alias")
	}
}
