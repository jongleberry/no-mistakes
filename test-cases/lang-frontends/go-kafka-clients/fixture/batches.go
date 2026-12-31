package kafkaclients

import (
	"example.org/other"
	"github.com/segmentio/kafka-go"
	"github.com/twmb/franz-go/pkg/kgo"
)

func PublishBatch(topic string) {
	_ = []kafka.Message{{Topic: "orders.batch"}}
	_ = []*kgo.Record{{Topic: "orders.pointer"}}
	_ = map[string]*kafka.WriterConfig{"a": {Topic: "orders.map"}}
	_ = [2]kafka.Message{1: {Topic: "orders.array"}}
	_ = map[string][]*kgo.Record{"b": {{Topic: "orders.nested"}}}
	_, _ = kgo.NewClient(kgo.DefaultProduceTopic("orders.default"))
	_ = kgo.DefaultProduceTopic(topic)
	_ = other.DefaultProduceTopic("wrong.default")
	_ = []other.Message{{Topic: "wrong.slice"}}
	_ = []*other.Record{{Topic: "wrong.pointer"}}
}
