package demo

import (
	"os"
	"testing"
)

func TestDirectory(t *testing.T) {
	if _, err := os.ReadDir("alias"); err != nil {
		t.Fatal(err)
	}
}
