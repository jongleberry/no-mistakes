package widget

import "testing"

func TestOther(t *testing.T) {
    if Widget() != 1 { t.Fatal("other") }
}
