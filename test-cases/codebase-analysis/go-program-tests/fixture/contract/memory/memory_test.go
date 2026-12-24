package memory

import "testing"

func TestLoad(t *testing.T) {
	if (Memory{}).Load() != "memory" {
		t.Fatal("wrong load")
	}
}
