package kafkaclients

import "example.com/kafkaclients/events"

type Wrapper struct{ consumer events.Subscriber }

func (s Wrapper) Run() {
	_ = s.consumer.Subscribe("orders.wrapper", nil)
}
