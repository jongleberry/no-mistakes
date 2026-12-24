package client

import "testing"

func TestLoadUsers(t *testing.T) {
	if _, err := LoadUsers(); err != nil {
		t.Fatal(err)
	}
}
