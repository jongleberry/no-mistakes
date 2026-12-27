package billing

func Total(prices []int, discount int) int {
	total := 0
	for _, price := range prices {
		if price > discount {
			total += price - discount
		}
	}
	return total
}
