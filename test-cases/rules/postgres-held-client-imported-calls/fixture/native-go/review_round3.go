package orders

import (
	"context"
	"example.invalid/courier/v2"
	"github.com/jackc/pgx/v5/pgxpool"
	"golang.org/x/sync/semaphore"
)

func localSemaphoreClean(ctx context.Context) {
	sem := semaphore.NewWeighted(4)
	_ = sem.Acquire(ctx, 1)
	courier.Send(ctx)
	sem.Release(1)
}

func versionedImportAndParallelAssign(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	courier.Send(ctx)
	n, err := 1, courier.Send(ctx)
	_, _ = n, err
	var _ = courier.Send(ctx)
	_, _ = pgxpool.New(ctx, courier.Send(ctx))
	func(_ string) {}(courier.Send(ctx))
	conn.Release()

	courier.Send(ctx)
	a, b := 1, courier.Send(ctx)
	_, _ = a, b
	var _ = courier.Send(ctx)
	_, _ = pgxpool.New(ctx, courier.Send(ctx))
	func(_ string) {}(courier.Send(ctx))
}

func distinctPoolsAcrossBranches(ctx context.Context, flag bool) {
	a, _ := pgxpool.New(ctx, "postgres://example.invalid/a")
	b, _ := pgxpool.New(ctx, "postgres://example.invalid/b")
	if flag {
		a, _ = pgxpool.New(ctx, "postgres://example.invalid/a2")
	} else {
		b, _ = pgxpool.New(ctx, "postgres://example.invalid/b2")
	}
	conn, _ := a.Acquire(ctx)
	b.Exec(ctx, "select 1")
	conn.Release()
}

func deepLeaf(ctx context.Context) { courier.Send(ctx) }
func deep5(ctx context.Context)    { deepLeaf(ctx) }
func deep4(ctx context.Context)    { deep5(ctx) }
func deep3(ctx context.Context)    { deep4(ctx) }
func deep2(ctx context.Context)    { deep3(ctx) }
func deep1(ctx context.Context)    { deep2(ctx) }

func deepHelperChain(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	deep1(ctx)
	conn.Release()
	deep1(ctx)
}
