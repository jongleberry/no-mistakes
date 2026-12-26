// café
package workers

import "demo/shop/money"

func HandleRefunded(consumer Consumer) string {
	_ = consumer.SubscribeTopics([]string{"orders.refunded"}, nil)
	return money.Format(100)
}
