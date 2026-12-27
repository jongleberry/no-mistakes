package consumer

import (
	"testing"

	"example.org/shop/store"
)

func TestQuery(t *testing.T) {
	if store.Get() == "" {
		t.Fatal()
	}
}
