package money_test

import (
	"testing"

	"example.com/shop/money"
)

func TestCents(t *testing.T) {
	if money.Cents(1) != 100 {
		t.Fail()
	}
}
