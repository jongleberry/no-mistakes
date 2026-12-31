package kafkaclients

func pointerService() {
	s := &Service{}
	_ = s.consumer.Subscribe("orders.pointer", nil)
}
