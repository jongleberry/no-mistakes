package widget

import "testing"

func TestRange(t *testing.T) {
	for _, item := range []int{1} {
		if item != 1 {
			t.Fatal(item)
		}
	}
}
