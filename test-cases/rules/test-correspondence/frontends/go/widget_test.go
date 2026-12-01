package widget

import "testing"

func TestWidget(t *testing.T) {
	if Widget() != 1 {
		t.Fatal("widget")
	}
}
