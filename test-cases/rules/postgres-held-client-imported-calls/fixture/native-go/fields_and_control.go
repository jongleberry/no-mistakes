package orders

import (
	"context"
	"example.invalid/courier"
	"github.com/jackc/pgx/v5/pgxpool"
	"golang.org/x/sync/semaphore"
)

var pkgPool *pgxpool.Pool
var pkgSem *semaphore.Weighted

type OrderStore struct {
	pool *pgxpool.Pool
	sem  *semaphore.Weighted
}

func (s *OrderStore) fieldHeldPool(ctx context.Context) {
	conn, _ := s.pool.Acquire(ctx)
	courier.Send(ctx)
	s.pool.Exec(ctx, "select 1")
	conn.Release()
	courier.Send(ctx)
}

func (s *OrderStore) nonPoolFieldClean(ctx context.Context) {
	_ = s.sem.Acquire(ctx, 1)
	courier.Send(ctx)
}

func packageVarPoolAndClean(ctx context.Context) {
	conn, _ := pkgPool.Acquire(ctx)
	courier.Send(ctx)
	pkgPool.Exec(ctx, "select 1")
	conn.Release()

	_ = pkgSem.Acquire(ctx, 1)
	courier.Send(ctx)
}

func unannotatedFactoryPool(ctx context.Context) {
	pool := loadRuntimePool(ctx)
	conn, _ := pool.Acquire(ctx)
	courier.Send(ctx)
	pool.Acquire(ctx)
	conn.Release()
}

func controlStatementsWhileHeld(ctx context.Context, pool *pgxpool.Pool, kind int, anyVal any, ch chan int) {
	conn, _ := pool.Acquire(ctx)
	defer conn.Release()

	switch kind {
	case 1:
		courier.Send(ctx)
	default:
		_ = kind
	}

	switch anyVal.(type) {
	case string:
		courier.Send(ctx)
	}

	select {
	case <-ch:
		courier.Send(ctx)
	default:
		_ = kind
	}

	go courier.Send(ctx)
	go func() {
		conn.Release()
	}()

done:
	courier.Send(ctx)
}

func releaseThenQuery(ctx context.Context, a *pgxpool.Pool, b *pgxpool.Pool) {
	conn, _ := a.Acquire(ctx)
	conn.Release()
	b.Exec(ctx, "select 1")
}

func conditionalReleaseThenQuery(ctx context.Context, a *pgxpool.Pool, b *pgxpool.Pool, flag bool) {
	conn, _ := a.Acquire(ctx)
	if flag {
		conn.Release()
	}
	b.Exec(ctx, "select 1")
}

func closureDeferThenQuery(ctx context.Context, a *pgxpool.Pool, b *pgxpool.Pool) {
	func() {
		conn, _ := a.Acquire(ctx)
		defer conn.Release()
	}()
	b.Exec(ctx, "select 1")
}

func helperSummaryReleases(ctx context.Context, pool *pgxpool.Pool, flag bool) {
	releaseThenQuery(ctx, pool, pool)
	closureDeferThenQuery(ctx, pool, pool)
	conditionalReleaseThenQuery(ctx, pool, pool, flag)
}
