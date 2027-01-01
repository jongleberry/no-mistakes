package billing

import "fmt"

func computeTotal(prices []int, discount int) int {
	total := 0
	for _, price := range prices {
		if price > discount {
			total += price - discount
		}
	}
	fmt.Println(total)
	return total
}
