package orders

import (
	"context"
	"example.com/pgxpool"
	"example.invalid/courier"
)

func fakePgxpoolNotDriver(ctx context.Context, p *pgxpool.Pool) {
	conn, _ := p.Acquire(ctx)
	courier.Send(ctx)
	conn.Release()

	local, _ := pgxpool.New(ctx, "example")
	c2, _ := local.Acquire(ctx)
	courier.Send(ctx)
	c2.Release()
}
