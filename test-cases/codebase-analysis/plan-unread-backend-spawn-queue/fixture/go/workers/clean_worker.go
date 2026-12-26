package workers

import "demo/shop/money"

type Consumer interface {
	SubscribeTopics(topics []string, rebalanceCb any) error
}

func HandlePaid(consumer Consumer) string {
	_ = consumer.SubscribeTopics([]string{"orders.paid"}, nil)
	return money.Format(100)
}
