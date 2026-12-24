package notify

import (
	"context"
	"log"
	"net/http"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
)

const placed = "https://example.com/placed"

// A request that a helper makes before it gives the connection back is certain.

func tellThenCommit(ctx context.Context, tx pgx.Tx) {
	defer tx.Rollback(ctx)
	http.Get(placed)
	_ = tx.Commit(ctx)
}

func askThenCommit(ctx context.Context, tx pgx.Tx) error {
	defer tx.Rollback(ctx)
	resp, err := http.Get(placed)
	if err != nil {
		return err
	}
	_ = resp.Body.Close()
	return tx.Commit(ctx)
}

func tellThenStop(ctx context.Context, tx pgx.Tx, stop bool) {
	http.Get(placed)
	if stop {
		return
	}
	_ = tx.Commit(ctx)
}

func askThenStop(ctx context.Context, tx pgx.Tx, stop bool) {
	_, _ = http.Get(placed)
	if stop {
		return
	}
	_ = tx.Commit(ctx)
}

func TellsFirst(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	tellThenCommit(ctx, tx) // reported
}

func AsksFirst(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = askThenCommit(ctx, tx) // reported
}

func TellsAndStops(ctx context.Context, pool *pgxpool.Pool, stop bool) {
	tx, _ := pool.Begin(ctx)
	tellThenStop(ctx, tx, stop) // reported
}

func AsksAndStops(ctx context.Context, pool *pgxpool.Pool, stop bool) {
	tx, _ := pool.Begin(ctx)
	askThenStop(ctx, tx, stop) // reported
}

// A name that the function declares itself is not the helper of the package.

func finish(ctx context.Context, tx pgx.Tx) {
	_ = tx.Commit(ctx)
}

func Given(ctx context.Context, pool *pgxpool.Pool, finish func(context.Context, pgx.Tx)) {
	tx, _ := pool.Begin(ctx)
	finish(ctx, tx)
	http.Get(placed) // unproven
}

func Local(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	finish := func(context.Context, pgx.Tx) {}
	finish(ctx, tx)
	http.Get(placed) // unproven
}

func forward(ctx context.Context, tx pgx.Tx, finish func(context.Context, pgx.Tx)) {
	finish(ctx, tx)
}

func Forwarded(ctx context.Context, pool *pgxpool.Pool, done func(context.Context, pgx.Tx)) {
	tx, _ := pool.Begin(ctx)
	forward(ctx, tx, done)
	http.Get(placed) // unproven
}

// A helper that also logs: only its request is judged.

func announce() {
	http.Get(placed)
	log.Println("sent")
}

func Announced(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	_ = commit(ctx, tx)
	announce()
}

func Announces(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	announce() // reported
	_ = commit(ctx, tx)
}

// The arguments of a goroutine are made before it starts.

func probe() int {
	resp, err := http.Get(placed)
	if err != nil {
		return 0
	}
	return resp.StatusCode
}

func record(status int) {}

func Probed(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	go record(probe()) // reported
	_ = commit(ctx, tx)
}

// The two forms of one request are one line.

func both() {
	http.Get(placed)
	_, _ = http.Get(placed)
}

func Both(ctx context.Context, pool *pgxpool.Pool, u *unit) {
	tx, _ := pool.Begin(ctx)
	keep(u, tx)
	both() // unproven
}
