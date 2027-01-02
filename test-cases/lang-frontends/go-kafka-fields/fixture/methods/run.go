package methods

import "github.com/confluentinc/confluent-kafka-go/v2/kafka"

func (s Service) Run(client *kafka.Consumer) {
	s.consumer = client
	_ = s.consumer.Subscribe("orders.method", nil)
}
