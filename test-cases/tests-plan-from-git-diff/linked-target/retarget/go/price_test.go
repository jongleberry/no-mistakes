package demo

import (
	"os"
	"testing"
)

func TestPrice(t *testing.T) {
	if _, err := os.ReadFile("alias/price.txt"); err != nil {
		t.Fatal(err)
	}
}
