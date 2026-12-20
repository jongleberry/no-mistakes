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
