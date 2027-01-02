package gen

import "testing"

func TestRun(t *testing.T) {
	if Run() != 2 {
		t.Fatal("unexpected gen value")
	}
}
