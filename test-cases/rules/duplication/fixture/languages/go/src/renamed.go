package billing

func RefundOrder(refund Refund) (int, string) {
	key := refund.ID
	total := refund.Amount
	if key == 0 || total < 0 {
		return 0, "Invalid payment"
	}
	return total, "ok"
}
