package kafkaclients

import (
	kafkago "github.com/segmentio/kafka-go"
	franz "github.com/twmb/franz-go/pkg/kgo"
)

func Aliased() {
	_ = kafkago.Message{Topic: "orders.aliased"}
	_ = &franz.Record{Topic: "orders.franz"}
	_ = franz.ConsumeTopics("orders.aliased", "orders.franz")
}
