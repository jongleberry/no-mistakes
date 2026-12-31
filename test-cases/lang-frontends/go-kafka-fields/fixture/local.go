package kafkaclients

import (
	"github.com/confluentinc/confluent-kafka-go/v2/kafka"
	"github.com/nats-io/nats.go"
)

type Local struct{ consumer *kafka.Consumer }
type Other struct{ consumer *nats.Conn }

func start(a *Local, b Other) {
	_ = a.consumer.Subscribe("orders.local", nil)
	_, _ = b.consumer.Subscribe("wrong.topic", func(*nats.Msg) {})
}
