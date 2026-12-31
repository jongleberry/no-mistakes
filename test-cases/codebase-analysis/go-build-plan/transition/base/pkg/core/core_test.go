package core

import "testing"

func TestValue(t *testing.T) {
	if Value()+Helper() != 3 {
		t.Fatal("unexpected")
	}
}
