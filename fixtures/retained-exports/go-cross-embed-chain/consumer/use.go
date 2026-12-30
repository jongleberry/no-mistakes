package consumer

import "example.org/promotedchain/relay"

type Forwarder interface{ Forwarded() string }

var _ Forwarder = relay.Current
