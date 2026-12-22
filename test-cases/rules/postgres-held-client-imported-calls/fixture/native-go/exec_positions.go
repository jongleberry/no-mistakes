package orders

import (
	"context"
	"example.invalid/courier"
	"github.com/jackc/pgx/v5/pgxpool"
)

var execPool *pgxpool.Pool

var pkgFuncLit = func(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	courier.Send(ctx)
	conn.Release()
}

var _ = func() int {
	ctx := context.Background()
	conn, _ := execPool.Acquire(ctx)
	courier.Send(ctx)
	conn.Release()
	return 0
}()

func dynamicReceiverWithDriver(ctx context.Context) {
	conn, _ := getPool().Acquire(ctx)
	conn.Release()
}
