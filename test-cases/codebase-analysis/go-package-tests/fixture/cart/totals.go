package cart

func Total(cents int) int {
	discount := cents / 5
	return cents - discount
}
