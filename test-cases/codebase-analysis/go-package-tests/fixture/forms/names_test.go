package forms

import "testing"

func TestLimit(t *testing.T) {
	if limit != 3 {
		t.Fatal("wrong limit")
	}
}
