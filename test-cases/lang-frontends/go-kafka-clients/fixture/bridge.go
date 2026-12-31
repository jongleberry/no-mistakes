package kafkaclients

import (
	ck "github.com/confluentinc/confluent-kafka-go/v2/kafka"
	"github.com/nats-io/nats.go"
	kg "github.com/segmentio/kafka-go"
	"example.org/other"
)

func Bridge(nc *nats.Conn, unknown interface{ Subscribe(string, any) error }) {
	consumer, _ := ck.NewConsumer(nil)
	_ = consumer.Subscribe("orders.direct", nil)
	_, _ = nc.Subscribe("orders.created", func(msg *nats.Msg) {})
	_ = other.ReaderConfig{Topic: "wrong.reader", GroupTopics: []string{"wrong.group"}}
	_ = other.WriterConfig{Topic: "wrong.writer"}
	_ = kg.ReaderConfig{GroupTopics: []string{`orders.grouped`}}
	_ = unknown.Subscribe("orders.updated", nil)
}

func Shadow(consumer *ck.Consumer, nc *nats.Conn) {
	{
		consumer := nc
		_, _ = consumer.Subscribe("nats.shadow", nil)
	}
	_ = consumer.Subscribe("orders.direct", nil)
}
