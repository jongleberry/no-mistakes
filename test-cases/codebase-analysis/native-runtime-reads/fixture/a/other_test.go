package a

import (
	"os"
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

func scopes(readers []interface{ Open(string) }, channel chan interface{ Open(string) }, value any) {
	for _, files := range readers {
		files.Open("unknown.txt")
		_, _ = os.ReadFile("second.txt")
	}
	select {
	case files := <-channel:
		files.Open("unknown.txt")
		_, _ = os.ReadFile("second.txt")
	default:
	}
	switch files := value.(type) {
	case interface{ Open(string) }:
		files.Open("unknown.txt")
		_, _ = os.ReadFile("second.txt")
	}
	_, _ = files.Open("restored.txt")
}
