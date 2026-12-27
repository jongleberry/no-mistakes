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

func shadowed(files interface{ ReadFile(string) }) {
	files.ReadFile("unknown.txt")
}

func TestInit(t *testing.T) {
	files, err := files.Open("initializer.txt")
	if err != nil {
		t.Fatal(err)
	}
	defer files.Close()
}
