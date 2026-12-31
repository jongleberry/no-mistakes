package kafkaclients

import "github.com/nats-io/nats.go"

func SubscribeNats(nc *nats.Conn) {
	_, _ = nc.Subscribe("orders.created", func(msg *nats.Msg) {})
	_, _ = nc.Subscribe("nats.only", func(msg *nats.Msg) {})
}
