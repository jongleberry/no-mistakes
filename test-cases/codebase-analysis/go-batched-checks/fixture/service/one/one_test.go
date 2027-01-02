package one

import "testing"

func TestCompute(t *testing.T) {
	if Compute() != 11 {
		t.Fatal("unexpected result")
	}
}
