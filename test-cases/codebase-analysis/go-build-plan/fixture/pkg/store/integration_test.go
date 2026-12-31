//go:build integration

package store

import "testing"

func TestStoreIntegration(t *testing.T) {
	if Value() != 1 {
		t.Fatal("bad")
	}
}
