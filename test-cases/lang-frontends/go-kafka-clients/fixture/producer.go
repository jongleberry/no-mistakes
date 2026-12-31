package kafkaclients

func Publish() {
	_ = kafka.NewWriter(kafka.WriterConfig{Brokers: []string{"broker:9092"}, Topic: "orders.created"})
	_ = kafka.Message{Topic: "orders.updated"}
	_ = &kgo.Record{Topic: "orders.archived"}
	_ = kafka.Message{Topic: "orders.grouped"}
	_ = &kgo.Record{Topic: "orders.direct"}
	_ = Message{Topic: "ignored.generic"}
}
