package orders

import (
	"context"
	"example.invalid/courier"
	"example.invalid/tracing"
	"github.com/jackc/pgx/v5/pgxpool"
	"time"
)

// A deferred call on a type this file does not declare is no evidence of a pool.
func deferredSpanClean(ctx context.Context, tracer *tracing.Tracer) {
	defer tracer.Begin(ctx, "orders").End()
	defer func() {
		tracer.Begin(ctx, "cleanup")
	}()
}

func deferredAuditClean(ctx context.Context, pool *pgxpool.Pool, audit *tracing.Audit) {
	tx, _ := pool.Begin(ctx)
	defer tx.Rollback(ctx)
	defer audit.Exec(ctx, "done")
	defer audit.Span(ctx).Begin(ctx)
	tx.Exec(ctx, "select 1")
}

func deferredKnownPool(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	defer tx.Rollback(ctx)
	defer func() {
		pool.Exec(ctx, "select 1") // reported: held-pool-query
	}()
	tx.Exec(ctx, "select 2")
}

func logStats(ctx context.Context, pool *pgxpool.Pool) {
	_, cancel := context.WithTimeout(ctx, time.Second)
	defer cancel()
	pool.Stat()
}

func helperDefersCancelClean(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	logStats(ctx, pool)
	conn.Release()
}

func traceStats(ctx context.Context, pool *pgxpool.Pool, tracer *tracing.Tracer) {
	defer tracer.Span(ctx).Begin(ctx)
	pool.Stat()
}

func helperDefersSpanClean(ctx context.Context, pool *pgxpool.Pool, tracer *tracing.Tracer) {
	conn, _ := pool.Acquire(ctx)
	traceStats(ctx, pool, tracer)
	conn.Release()
	courier.Send(ctx)
}

func drainLater(ctx context.Context, pool *pgxpool.Pool) {
	defer drain(ctx, pool)
	pool.Stat()
}

func helperDefersUnknownWithPool(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	drainLater(ctx, pool) // reported: unanalyzable
	conn.Release()
}
