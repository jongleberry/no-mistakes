package worker

import (
	"context"
	"net"
)

type Listener struct {
	dialer Dialer
}

type Dialer interface {
	Conn(ctx context.Context) (net.Conn, error)
}

// Ping only shares the words of a pgxpool checkout.
func (l *Listener) Ping(ctx context.Context) error {
	conn, err := l.dialer.Conn(ctx)
	if err != nil {
		return err
	}
	defer conn.Close()
	return nil
}
