package kafkaclients

import ck "github.com/confluentinc/confluent-kafka-go/v2/kafka"

type Service struct{ consumer *ck.Consumer }
type Dynamic struct {
	consumer interface{ Subscribe(string, any) error }
}
