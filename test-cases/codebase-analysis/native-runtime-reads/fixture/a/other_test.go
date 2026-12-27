package a

import (
	files "os"
	"testing"
)

func TestOther(t *testing.T) {
	_, _ = files.Open(`input.txt`)
	_, _ = files.ReadDir("entries")
	name := "unknown.txt"
	_, _ = files.ReadFile(name)
}
