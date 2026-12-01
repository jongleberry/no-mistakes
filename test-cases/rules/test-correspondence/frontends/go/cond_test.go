package widget

import "testing"

func TestCond(t *testing.T) {
	var _ interface{ Check(cond bool) }
	if cond {
		return
	}
	t.Fatal("cond")
}
