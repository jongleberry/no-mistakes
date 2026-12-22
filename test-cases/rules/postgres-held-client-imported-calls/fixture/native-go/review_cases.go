package orders

import (
	"context"
	"database/sql"
	"example.invalid/courier"
	"github.com/jackc/pgx/v5/pgxpool"
)

func checkAliased(ctx context.Context, a *pgxpool.Pool, b *pgxpool.Pool) {
	conn, _ := a.Acquire(ctx)
	b.Exec(ctx, "select 1")
	conn.Release()
}

func aliasPoolHelper(ctx context.Context, p *pgxpool.Pool) {
	q := p
	q.Exec(ctx, "select 1")
}

func queryBothAndSend(ctx context.Context, a *pgxpool.Pool, b *pgxpool.Pool) {
	a.Exec(ctx, "select 1")
	b.Exec(ctx, "select 2")
	courier.Send(ctx)
}

func loopCarriedHold(ctx context.Context, pool *pgxpool.Pool, items []int) {
	for range items {
		leaked, _ := pool.Acquire(ctx)
		_ = leaked
	}
}

func reviewFlowCases(ctx context.Context, pool *pgxpool.Pool, other *pgxpool.Pool, flag bool) error {
	checkAliased(ctx, pool, pool)
	first, _ := pgxpool.New(ctx, "postgres://example.invalid/a")
	second, _ := pgxpool.New(ctx, "postgres://example.invalid/b")
	checkAliased(ctx, first, second)

	c1, _ := pool.Acquire(ctx)
	aliasPoolHelper(ctx, pool)
	queryBothAndSend(ctx, other, pool)
	sink(courier.Send(ctx))
	c1.Release()

	c2, _ := pool.Acquire(ctx)
	func() {
		if flag {
			defer c2.Release()
		}
	}()
	pool.Exec(ctx, "select 1")
	c2.Release()

	if c3, err := pool.Acquire(ctx); err == nil {
		courier.Send(ctx)
		c3.Release()
	}

	c4, _ := pool.Acquire(ctx)
	defer c4.Release()
	return courier.Send(ctx)
}

func databaseSqlCases(ctx context.Context, db *sql.DB) {
	conn, _ := db.Conn(ctx)
	db.ExecContext(ctx, "select 1")
	conn.Close()

	tx, _ := db.BeginTx(ctx, nil)
	tx.Rollback()
	courier.Send(ctx)

	func() {
		tx2, _ := db.Begin()
		defer tx2.Commit()
	}()
	courier.Send(ctx)
}

func discardedCheckout(ctx context.Context, pool *pgxpool.Pool) {
	_, _ = pool.Acquire(ctx)
	pool.Exec(ctx, "select 1")
}

func forClauseAndCondition(ctx context.Context, pool *pgxpool.Pool, flag bool) {
	conn, _ := pool.Acquire(ctx)
	for i := 0; i < 1; i++ {
		courier.Send(ctx)
	}
	for flag {
		break
	}
	conn.Release()
}
