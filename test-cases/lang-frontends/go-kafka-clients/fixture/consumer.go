package kafkaclients

import (
	"github.com/confluentinc/confluent-kafka-go/v2/kafka"
	kafkago "github.com/segmentio/kafka-go"
	"github.com/twmb/franz-go/pkg/kgo"
)

func Consume(consumer *kafka.Consumer) {
	_ = kafkago.ReaderConfig{Topic: "orders.created"}
	_ = kafkago.ReaderConfig{GroupTopics: []string{"orders.grouped"}}
	_ = kgo.ConsumeTopics("orders.updated", "orders.archived")
	_ = consumer.Subscribe("orders.direct", nil)
	_ = consumer.Subscribe("^orders.*", nil)
	_ = consumer.Subscribe(dynamicTopic, nil)
}
