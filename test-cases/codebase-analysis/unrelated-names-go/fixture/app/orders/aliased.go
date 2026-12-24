package orders

import (
	. "example.com/demo/money"
	tick "example.com/shared/clock"
)

func Total() Amount {
	tick.Now()
	return Amount(1)
}
