package orders

// Receiver-origin matrix for Go held-client analysis.
//
// | Origin                | Example                                         | Expected                    |
// |-----------------------|-------------------------------------------------|-----------------------------|
// | Typed parameter       | pool *pgxpool.Pool                              | proven pool (external-call) |
// | Field                 | s.pool (*pgxpool.Pool)                          | proven pool (external-call) |
// | Constructor           | pgxpool.New(ctx, dsn)                           | proven pool (external-call) |
// | Proven non-pool       | semaphore.NewWeighted / conn.Begin().Exec       | clean                       |
// | Factory               | other := loadRuntimePool(ctx); other.Exec(...)  | unanalyzable                |
// | Import                | extPkgPool.Acquire(ctx)                         | unanalyzable                |
// | Interface / Any / Alias | Pooler / any / PoolAlias / interface field    | unanalyzable                |
// | Untyped               | u := loadRuntimePool(ctx); u.Acquire(ctx)       | unanalyzable                |
// | Same-named non-driver | fake_pgxpool.go (example.com/pgxpool)           | unanalyzable                |

import (
	"context"
	"example.invalid/courier"
	"example.invalid/extpool"
	"github.com/jackc/pgx/v5/pgxpool"
	"golang.org/x/sync/semaphore"
)

type Pooler interface {
	Acquire(ctx context.Context) (any, error)
}

type PoolAlias = *pgxpool.Pool

type OriginStore struct {
	pool  *pgxpool.Pool
	iface Pooler
}

var extPkgPool extpool.Client

func originTypedAndConstructor(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	tx, _ := conn.Begin(ctx)
	tx.Exec(ctx, "select 1")
	other := loadRuntimePool(ctx)
	other.Exec(ctx, "select 1")
	courier.Send(ctx)
	conn.Release()

	local, _ := pgxpool.New(ctx, "postgres://example.invalid/local")
	c2, _ := local.Acquire(ctx)
	courier.Send(ctx)
	c2.Release()

	sem := semaphore.NewWeighted(1)
	_ = sem.Acquire(ctx, 1)
	courier.Send(ctx)
	sem.Release(1)
}

func (s *OriginStore) originFields(ctx context.Context) {
	conn, _ := s.pool.Acquire(ctx)
	courier.Send(ctx)
	conn.Release()

	_, _ = s.iface.Acquire(ctx)
}

func originUncertainTypes(ctx context.Context, pAny any, pIface Pooler, pAlias PoolAlias) {
	_, _ = pAny.Acquire(ctx)
	_, _ = pIface.Acquire(ctx)
	_, _ = pAlias.Acquire(ctx)
	_, _ = extPkgPool.Acquire(ctx)
}
