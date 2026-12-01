package widget

import "testing"

func TestShadowed(t *testing.T) {
	Shadowed := func() { t.Log("local") }
	Shadowed()
}
