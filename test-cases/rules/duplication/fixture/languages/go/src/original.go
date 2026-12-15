package billing

func SendOrder(order Order) (int, string) {
	id := order.ID
	amount := order.Amount
	if id == 0 || amount < 0 {
		return 0, "Invalid payment"
	}
	return amount, "ok"
}
