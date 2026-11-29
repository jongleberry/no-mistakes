package widget

import "testing"

func TestWidget(t *testing.T) {
	if widget() != 1 {
		t.Fatal("widget")
	}
}
