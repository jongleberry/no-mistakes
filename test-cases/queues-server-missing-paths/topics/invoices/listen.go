package invoices

func listen() {
	consumer.SubscribeTopics([]string{"invoices"}, nil)
}
