package invoices

func publish() {
	_ = &Writer{Topic: "invoices"}
}
