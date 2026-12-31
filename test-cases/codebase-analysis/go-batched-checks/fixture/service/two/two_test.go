package two

import "testing"

func TestCompute(t *testing.T) {
	if Compute() != 12 {
		t.Fatal("unexpected result")
	}
}
