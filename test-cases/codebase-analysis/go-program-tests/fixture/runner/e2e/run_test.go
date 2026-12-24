package e2e

import (
	"os/exec"
	"testing"
)

func TestRun(t *testing.T) {
	out, err := exec.Command("go", "run", "../cmd/server").Output()
	if err != nil || string(out) != "hello\n" {
		t.Fatal(string(out), err)
	}
}
