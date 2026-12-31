package kafkaclients

import "github.com/segmentio/kafka-go"

var writers = []kafka.WriterConfig{
	{Topic: "orders.created"},
	{Topic: "orders.local"},
	{Topic: "orders.short"},
	{Topic: "orders.var"},
	{Topic: "wrong.topic"},
	{Topic: "orders.unknown"},
}
