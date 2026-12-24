package shared

import "testing"

func TestLimit(t *testing.T) {
	if Limit() != 5 {
		t.Fatal("wrong limit")
	}
}
