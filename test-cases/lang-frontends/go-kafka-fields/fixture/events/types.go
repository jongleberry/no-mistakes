package events

import "github.com/confluentinc/confluent-kafka-go/v2/kafka"

type Consumer = kafka.Consumer
type Subscriber interface{ Subscribe(string, any) error }
