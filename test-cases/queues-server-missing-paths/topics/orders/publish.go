package orders

func publish() {
	_ = &Writer{Topic: "orders"}
}
