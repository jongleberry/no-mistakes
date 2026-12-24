package cart

func Label(cents int) string {
	if discount(cents) > 0 {
		return "sale"
	}
	return "full"
}
