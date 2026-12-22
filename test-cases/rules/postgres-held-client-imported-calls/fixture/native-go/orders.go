package orders

import (
	"context"
	"example.invalid/courier"
	"example.invalid/ledger"
	"github.com/jackc/pgx/v5/pgxpool"
)

func reserve(ctx context.Context, pool *pgxpool.Pool) {
	second, _ := pool.Acquire(ctx)
	second.Release()
}

func sameAndDistinct(ctx context.Context, primary *pgxpool.Pool, other *pgxpool.Pool) {
	conn, _ := primary.Acquire(ctx)
	conn.Query(ctx, "select 1")
	other.Acquire(ctx)
	primary.Acquire(ctx)
	conn.Release()
	courier.Send(ctx)
}

func equalDsnDistinctPools(ctx context.Context) {
	first, _ := pgxpool.New(ctx, "postgres://example.invalid/orders")
	second, _ := pgxpool.New(ctx, "postgres://example.invalid/orders")
	conn, _ := first.Acquire(ctx)
	second.Acquire(ctx)
	conn.Release()
}

func externalBeforeAndAfter(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	courier.Send(ctx)
	conn.Release()
	courier.Send(ctx)
}

func oneArmAndAmbiguousRelease(ctx context.Context, pool *pgxpool.Pool, other *pgxpool.Pool, flag bool) {
	conn, _ := pool.Acquire(ctx)
	if flag {
		conn.Release()
	}
	courier.Send(ctx)

	c1, _ := pool.Acquire(ctx)
	c2, _ := other.Acquire(ctx)
	target := c1
	if flag {
		target = c2
	}
	target.Release()
	pool.Acquire(ctx)
}

func deferredCleanup(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	defer conn.Release()
	courier.Send(ctx)

	func() {
		inner, _ := otherPool(ctx)
		_ = inner
	}()
}

func scopedClosureDefer(ctx context.Context, pool *pgxpool.Pool) {
	func() {
		conn, _ := pool.Acquire(ctx)
		defer conn.Release()
		conn.Query(ctx, "select 1")
	}()
	courier.Send(ctx)
	pool.Acquire(ctx)
}

func helperAliasAndUncertain(ctx context.Context, pool *pgxpool.Pool, other *pgxpool.Pool, flag bool) {
	conn, _ := pool.Acquire(ctx)
	alias := reserve
	alias(ctx, other)
	alias(ctx, pool)
	ledger.Audit(ctx, pool)
	var opaque *pgxpool.Pool = ledger.LoadPool(ctx)
	opaque.Acquire(ctx)
	conn.Release()
}

func notify(ctx context.Context) {
	courier.Send(ctx)
}

func forwardReserve(ctx context.Context, pool *pgxpool.Pool) {
	reserve(ctx, pool)
}

func forwardUnresolved(ctx context.Context, pool *pgxpool.Pool) {
	unknownHelper(ctx, pool)
}

func branchesAndLoops(ctx context.Context, pool *pgxpool.Pool, flag bool, items []int) {
	conn, _ := pool.Acquire(ctx)
	if flag {
		conn.Release()
		return
	} else if len(items) > 0 {
		conn.Release()
	} else {
		conn.Release()
	}
	courier.Send(ctx)

	c2, _ := pool.Acquire(ctx)
	for range items {
		c2.Release()
	}
	notify(ctx)
	forwardReserve(ctx, pool)
	forwardUnresolved(ctx, pool)
	{
		c2.Release()
	}
	courier.Send(ctx)
}
