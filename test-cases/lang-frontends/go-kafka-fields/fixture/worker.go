package kafkaclients

func (s *Service) Run() {
	_ = s.consumer.Subscribe(`orders.created`, nil)
}

func (s Dynamic) Run() {
	_ = s.consumer.Subscribe("orders.unknown", nil)
}
