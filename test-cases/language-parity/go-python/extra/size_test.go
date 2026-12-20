package extra

import "testing"

func TestValue(t *testing.T) {
	if Size() < 1 {
		t.Fatal("empty")
	}
}

func TestOther(t *testing.T) {}
