package notify

import (
	"context"
	"errors"
	"log"
	"net/http"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"example.invalid/audit"
)

const undecidedURL = "https://example.com/undecided"

// Hand-off matrix: other-package calls, methods, and computed receivers with
// release, query, and acquire method names.

func AuditCommit(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = audit.Commit(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func AuditRollback(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = audit.Rollback(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func AuditExec(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = audit.Exec(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func AuditBegin(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = audit.Begin(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func (store) Commit(ctx context.Context, tx pgx.Tx) error   { return nil }
func (store) Rollback(ctx context.Context, tx pgx.Tx) error { return nil }
func (store) Release(conn *pgxpool.Conn)                    {}
func (store) Exec(ctx context.Context, tx pgx.Tx) error     { return nil }
func (store) Begin(ctx context.Context, tx pgx.Tx) error    { return nil }

func MethodCommit(ctx context.Context, pool *pgxpool.Pool, s store) {
	tx, _ := pool.Begin(ctx)
	_ = s.Commit(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func MethodRollback(ctx context.Context, pool *pgxpool.Pool, s store) {
	tx, _ := pool.Begin(ctx)
	_ = s.Rollback(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func MethodRelease(ctx context.Context, pool *pgxpool.Pool, s store) {
	conn, _ := pool.Acquire(ctx)
	s.Release(conn)
	_, _ = http.Get(undecidedURL) // unproven
}

func MethodExec(ctx context.Context, pool *pgxpool.Pool, s store) {
	tx, _ := pool.Begin(ctx)
	_ = s.Exec(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func MethodBegin(ctx context.Context, pool *pgxpool.Pool, s store) {
	tx, _ := pool.Begin(ctx)
	_ = s.Begin(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func newStore() store { return store{} }

func ComputedFinish(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	newStore().finish(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func ComputedCommit(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = newStore().Commit(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func ComputedExec(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = newStore().Exec(ctx, tx)
	_, _ = http.Get(undecidedURL) // unproven
}

func ComputedBegin(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = newStore().Begin(ctx, tx) // unproven
	_, _ = http.Get(undecidedURL) // unproven
}

// A deferred hand-off has not run yet when the request runs.
func DeferredAuditCommit(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	defer audit.Commit(ctx, tx)
	_, _ = http.Get(undecidedURL) // reported
}

// A helper that also receives the pool still drops its request after a release.
func pingWithPool(ctx context.Context, pool *pgxpool.Pool) {
	http.Get(undecidedURL)
}

func PingPoolAfterCommit(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = commit(ctx, tx)
	pingWithPool(ctx, pool)
}

func finishWithPool(ctx context.Context, pool *pgxpool.Pool, tx pgx.Tx) {
	_ = tx.Commit(ctx)
	http.Get(undecidedURL)
}

func FinishPool(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	finishWithPool(ctx, pool, tx)
}

// Undecided checkouts: field assignment, errors.Is, and non-adjacent err check.
type service struct {
	pool *pgxpool.Pool
	conn *pgxpool.Conn
}

func FieldCheckout(ctx context.Context, s *service) {
	var err error
	s.conn, err = s.pool.Acquire(ctx)
	if err != nil {
		return
	}
	s.conn.Release()
	resp, err := http.Get(undecidedURL) // unproven
	if err == nil {
		_ = resp.Body.Close()
	}
	http.Get(undecidedURL) // unproven
}

func ErrorsIsCheckout(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if errors.Is(err, context.DeadlineExceeded) {
		_, _ = http.Get(undecidedURL) // unproven
		http.Get(undecidedURL)        // unproven
		return err
	}
	_, _ = http.Get(undecidedURL) // reported
	conn.Release()
	return nil
}

func NonAdjacentErrCheck(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	log.Println("acquired")
	if err != nil {
		_, _ = http.Get(undecidedURL) // unproven
		http.Get(undecidedURL)        // unproven
		return err
	}
	_, _ = http.Get(undecidedURL) // reported
	conn.Release()
	return nil
}
