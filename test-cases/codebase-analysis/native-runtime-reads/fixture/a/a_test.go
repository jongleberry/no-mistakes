package a

import (
	"os"
	"testing"
)

func TestA(t *testing.T) {
	b, _ := os.ReadFile("testdata/x.txt")
	_ = b
}
