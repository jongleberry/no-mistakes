package orders

import (
	"context"
	"example.invalid/courier"
	"github.com/jackc/pgx/v5/pgxpool"
)

func fallthroughKeepsHold(ctx context.Context, pool *pgxpool.Pool, step int) {
	var conn *pgxpool.Conn
	switch step {
	case 1:
		conn, _ = pool.Acquire(ctx)
		fallthrough
	case 2:
		courier.Send(ctx) // reported: external-call
	}
	conn.Release()
}

func fallthroughThroughTwoCases(ctx context.Context, pool *pgxpool.Pool, step int) {
	var conn *pgxpool.Conn
	switch step {
	case 1:
		conn, _ = pool.Acquire(ctx)
		fallthrough
	case 2:
		conn.Exec(ctx, "select 1")
		fallthrough // the default case runs next
	default:
		pool.Exec(ctx, "select 2") // reported: held-pool-query
	}
	conn.Release()
}

func separateCasesClean(ctx context.Context, pool *pgxpool.Pool, step int) {
	switch step {
	case 1:
		conn, _ := pool.Acquire(ctx)
		conn.Exec(ctx, "select 1")
		conn.Release()
	case 2:
		courier.Send(ctx)
	}
}

func fallthroughAfterReleaseClean(ctx context.Context, pool *pgxpool.Pool, step int) {
	switch step {
	case 1:
		conn, _ := pool.Acquire(ctx)
		conn.Release()
		fallthrough
	case 2:
		courier.Send(ctx)
	}
}

func fallthroughReleasesClean(ctx context.Context, pool *pgxpool.Pool, done bool) {
	conn, _ := pool.Acquire(ctx)
	switch {
	case done:
		conn.Exec(ctx, "select 1")
		fallthrough
	default:
		conn.Release()
	}
	courier.Send(ctx)
}

func swappedPoolsStayDistinctClean(ctx context.Context, a *pgxpool.Pool, b *pgxpool.Pool) {
	a, b = b, a
	conn, _ := a.Acquire(ctx)
	b.Exec(ctx, "select 1")
	conn.Release()
}

func swappedPoolIsStillThePool(ctx context.Context, a *pgxpool.Pool, b *pgxpool.Pool) {
	conn, _ := a.Acquire(ctx)
	a, b = b, a
	a.Exec(ctx, "select 1")
	b.Exec(ctx, "select 2") // reported: held-pool-query
	conn.Release()
}

func swappedConnections(ctx context.Context, a *pgxpool.Pool, b *pgxpool.Pool) {
	first, _ := a.Acquire(ctx)
	second, _ := b.Acquire(ctx)
	first, second = second, first
	first.Release()
	b.Exec(ctx, "select 1")
	a.Exec(ctx, "select 2") // reported: held-pool-query
	second.Release()
}
