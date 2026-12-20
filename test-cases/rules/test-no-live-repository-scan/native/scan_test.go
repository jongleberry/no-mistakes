package scan_test

import (
	"os"
	"path/filepath"
	"testing"
)

func ownedDir(t *testing.T) string {
	dir := t.TempDir()
	return dir
}

func TestScans(t *testing.T) {
	_, _ = os.ReadDir(".")
	_, _ = os.ReadDir(os.TempDir())
	_, _ = os.ReadDir(t.TempDir())
	_, _ = os.ReadDir(ownedDir(t))
	_, _ = os.ReadDir("fixtures/sample")
	_, _ = filepath.Glob("fixtures/../src/*.go")
	_, _ = os.ReadDir(os.Getenv("SCAN_ROOT"))
}

func BenchmarkOwned(b *testing.B) { os.ReadDir(b.TempDir()) }

func TestSwap(t *testing.T) {
	root := t.TempDir()
	live := "."
	live, root = root, live
	os.ReadDir(root)
	os.ReadDir(live)
	_, root = unknownPair()
	os.ReadDir(root)
}

func TestWorkingDirectory(t *testing.T) {
	root, err := os.Getwd()
	if err != nil { t.Fatal(err) }
	os.ReadDir(root)
	root, _ = os.MkdirTemp("", "sample")
	os.ReadDir(root)
}

func TestWildcardBeforeFixture(t *testing.T) {
	_, _ = filepath.Glob("*/fixtures/*.go")
	_, _ = filepath.Glob(filepath.Join("*", "fixtures", "*.go"))
	_, _ = filepath.Glob("fixtures/*.go")
}

func TestConditionalWrites(t *testing.T) {
	flag := os.Getenv("FLAG") == "1"
	root := "."
	if flag {
		root = t.TempDir()
	}
	_, _ = os.ReadDir(root)

	sw := "."
	switch flag {
	case true:
		sw = t.TempDir()
	}
	_, _ = os.ReadDir(sw)

	lp := "."
	for i := 0; i < 1; i++ {
		lp = t.TempDir()
	}
	_, _ = os.ReadDir(lp)

	if flag {
		owned := t.TempDir()
		_, _ = os.ReadDir(owned)
	}
}
