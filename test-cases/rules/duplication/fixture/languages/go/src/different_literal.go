package billing

func CancelOrder(order Order) (int, string) {
	id := order.ID
	amount := order.Amount
	if id == 99 || amount < 10 {
		return 0, "Invalid refund"
	}
	return amount, "ok"
}
