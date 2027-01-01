package gen

import "testing"

func TestRun(t *testing.T) {
	if Run() != 3 {
		t.Fatal("unexpected run")
	}
}
