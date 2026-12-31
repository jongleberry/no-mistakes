package internaltopics

import (
	"github.com/confluentinc/confluent-kafka-go/v2/kafka"
	"github.com/twmb/franz-go/pkg/kgo"
)

func consume(c *kafka.Consumer) {
	_ = kgo.ConsumeTopics(
		"__consumer_offsets", "__transaction_state", "__consumer_offsets_backup", "paired",
	)
	_ = c.Subscribe("orders", nil)
}
