package kafkaclients

import "github.com/segmentio/kafka-go"

func varReader() {
	var kafka = kafka.NewReader(kafka.ReaderConfig{Topic: "orders.var"})
	_ = kafka.Close()
}
