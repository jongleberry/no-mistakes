package price

import (
	_ "embed"
	"strconv"
)

//go:embed rates/default.txt
var rate string

func Total(count int) int {
	price, _ := strconv.Atoi(rate)
	return count * price
}
