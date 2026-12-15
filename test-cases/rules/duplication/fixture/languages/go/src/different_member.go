package billing

func AuditOrder(order Order) (int, string) {
	id := order.Code
	amount := order.Balance
	if id == 0 || amount < 0 {
		return 0, "Invalid payment"
	}
	return amount, "ok"
}
