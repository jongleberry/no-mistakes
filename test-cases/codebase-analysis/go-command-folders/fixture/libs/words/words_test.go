package words

import "testing"

func TestSize(t *testing.T) {
	if Size() != 4 {
		t.Fatal("wrong value")
	}
}
