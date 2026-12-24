package price_test

import (
	"testing"

	"example.com/shop/price"
)

func TestFormat(t *testing.T) {
	if price.Format(100) != 1 || price.Round(250) != 2 {
		t.Fatal("wrong price")
	}
}
