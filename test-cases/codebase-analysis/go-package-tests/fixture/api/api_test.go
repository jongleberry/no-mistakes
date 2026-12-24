package api

import "testing"

func TestHandler(t *testing.T) {
	if Handler() != "sale" {
		t.Fatal("wrong label")
	}
}
