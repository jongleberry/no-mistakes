package kafkaclients

func valueService() {
	s := Service{}
	_ = s.consumer.Subscribe("orders.value", nil)
}
