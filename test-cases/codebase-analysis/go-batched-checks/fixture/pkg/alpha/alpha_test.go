package alpha

import "testing"

func TestSum(t *testing.T) {
	if Sum() != 2 {
		t.Fatal("unexpected sum")
	}
}
