package widget

import "testing"

func TestCond(t *testing.T) {
	if cond {
		return
	}
	t.Fatal("cond")
}
