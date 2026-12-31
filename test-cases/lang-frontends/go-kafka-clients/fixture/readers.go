package kafkaclients

import (
	"example.org/other"
	kg "github.com/segmentio/kafka-go"
)

func BatchReaders() {
	_ = []kg.ReaderConfig{{Topic: "orders.batch"}, {Topic: "orders.pointer"}}
	_ = [...]kg.ReaderConfig{{Topic: "orders.array"}, {Topic: "orders.map"}}
	_ = map[string]*kg.ReaderConfig{"a": {GroupTopics: []string{"orders.default", "orders.nested"}}}
	_ = []other.ReaderConfig{{Topic: "wrong.reader"}}
}
