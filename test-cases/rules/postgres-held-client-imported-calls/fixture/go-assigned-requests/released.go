package notify

import (
	"context"
	"net/http"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"example.invalid/audit"
)

const shipped = "https://example.com/shipped"

// The helpers that are read and give the connection back leave these requests quiet.

func Committed(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	if err := commit(ctx, tx); err != nil {
		return err
	}
	resp, err := http.Get(shipped)
	if err != nil {
		return err
	}
	http.Get(shipped)
	return resp.Body.Close()
}

func GivenBack(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	giveBack(conn)
	_, _ = http.Get(shipped)
}

func Passed(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = finishOrder(ctx, tx)
	_, _ = http.Get(shipped)
}

func RolledBack(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = saveAndCommit(ctx, tx)
	_, _ = http.Get(shipped)
}

func warm() {
	http.Get(shipped)
}

// The request is in a helper of this file, after the release.
func Warmed(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = commit(ctx, tx)
	warm()
}

// A helper that keeps the connection changes nothing.

func Kept(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = insert(ctx, tx)
	_, _ = http.Get(shipped) // reported
	_ = commit(ctx, tx)
}

func OnePath(ctx context.Context, pool *pgxpool.Pool, done bool) {
	tx, _ := pool.Begin(ctx)
	if done {
		_ = commit(ctx, tx)
	}
	_, _ = http.Get(shipped) // reported
}

// Nothing shows whether these calls give the connection back.

func Conditional(ctx context.Context, pool *pgxpool.Pool, done bool) {
	tx, _ := pool.Begin(ctx)
	commitWhen(ctx, tx, done)
	_, _ = http.Get(shipped) // unproven
}

func EarlyReturn(ctx context.Context, pool *pgxpool.Pool, empty bool) {
	tx, _ := pool.Begin(ctx)
	_ = commitUnless(ctx, tx, empty)
	_, _ = http.Get(shipped) // unproven
}

func Stored(ctx context.Context, pool *pgxpool.Pool, u *unit) {
	tx, _ := pool.Begin(ctx)
	keep(u, tx)
	_, _ = http.Get(shipped) // unproven
}

func OtherPackage(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	audit.Finish(ctx, tx)
	_, _ = http.Get(shipped) // unproven
}

type store struct{}

func (store) finish(ctx context.Context, tx pgx.Tx) {}

func Method(ctx context.Context, pool *pgxpool.Pool, s store) {
	tx, _ := pool.Begin(ctx)
	s.finish(ctx, tx)
	http.Get(shipped) // unproven
}

func commitThenTell(ctx context.Context, tx pgx.Tx) {
	_ = tx.Commit(ctx)
	_, _ = http.Get(shipped)
}

// The request is inside the helper, after its release, so this is quiet.
func Told(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	commitThenTell(ctx, tx)
}
