package audit

import (
	_ "embed"
	"strings"
	"testing"
)

//go:embed Gemfile.lock
var lock string

//go:embed sample.gemspec
var spec string

func TestVersion(t *testing.T) {
	if !strings.Contains(lock, "sample (1.0.0)") || !strings.Contains(spec, "1.0.0") {
		t.Fatal("expected version 1.0.0")
	}
}
