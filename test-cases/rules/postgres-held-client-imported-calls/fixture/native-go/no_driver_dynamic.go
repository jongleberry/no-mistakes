package orders

import (
	"context"
	"example.invalid/courier"
)

func dynamicReceiverWithoutDriver(ctx context.Context) {
	conn, _ := getPool().Acquire(ctx)
	courier.Send(ctx)
	conn.Release()
}
