package native

import (
	"example.com/native/alias"
	"testing"
)

func TestTotal(t *testing.T) {
	if alias.Price() != 1 {
		t.Fatal("bad total")
	}
}
