package kafkaclients

import "github.com/segmentio/kafka-go"

func shortReader() {
	kafka := kafka.NewReader(kafka.ReaderConfig{Topic: "orders.short"})
	_ = kafka.Close()
}
