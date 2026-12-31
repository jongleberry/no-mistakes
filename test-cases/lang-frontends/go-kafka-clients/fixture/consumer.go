package kafkaclients

func Consume() {
	_ = kafka.ReaderConfig{Topic: "orders.created"}
	_ = kafka.ReaderConfig{GroupTopics: []string{"orders.grouped"}}
	_ = kgo.ConsumeTopics("orders.updated", "orders.archived")
	_ = consumer.Subscribe("orders.direct", nil)
	_ = consumer.Subscribe("^orders.*", nil)
	_ = consumer.Subscribe(dynamicTopic, nil)
}
