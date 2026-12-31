package kafkaclients

import "example.com/kafkaclients/events"

type Alias struct{ consumer *events.Consumer }

func (s Alias) Run() {
	_ = s.consumer.Subscribe("orders.alias", nil)
}
