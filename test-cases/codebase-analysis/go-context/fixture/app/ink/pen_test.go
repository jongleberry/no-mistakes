package ink

import "testing"

func TestValue(t *testing.T) {
	if (Pen{}).Read() < 1 {
		t.Fatal("empty")
	}
}

func TestOther(t *testing.T) {}
