package misc

import "testing"

func TestNum(t *testing.T) {
	if Num() != 3 {
		t.Fatal("unexpected num")
	}
}
