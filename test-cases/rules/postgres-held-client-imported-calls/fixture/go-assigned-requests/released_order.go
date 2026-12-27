package notify

import (
	"context"
	"log"
	"net/http"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"example.invalid/mailer"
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

func shippedStatus() int {
	resp, err := http.Get(placed)
	if err != nil {
		return 0
	}
	return resp.StatusCode
}

func record(status int) {}

func Probed(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	go record(shippedStatus()) // reported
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

// A request after a helper that may have given the connection back.

func AfterAskThenStop(ctx context.Context, pool *pgxpool.Pool, stop bool) {
	tx, _ := pool.Begin(ctx)
	askThenStop(ctx, tx, stop) // reported
	http.Get(placed)           // unproven
}

func commitThenMaybeTell(ctx context.Context, tx pgx.Tx, done, tell bool) {
	if done {
		_ = tx.Commit(ctx)
		if tell {
			http.Get(placed)
		}
	}
}

func AfterCommitThenMaybeTell(ctx context.Context, pool *pgxpool.Pool, done, tell bool) {
	tx, _ := pool.Begin(ctx)
	commitThenMaybeTell(ctx, tx, done, tell)
	http.Get(placed)                         // unproven
}

// A `return` inside a closure that is called at once does not leave the helper.

func commitInside(ctx context.Context, tx pgx.Tx) {
	err := func() error { return tx.Commit(ctx) }()
	if err != nil {
		return
	}
	http.Get(placed)
}

func CommitsInside(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	commitInside(ctx, tx)
}

// A helper that only returns a closure with a request makes none.

func hook() func() {
	return func() { http.Get(placed) }
}

func hookThenCommit(ctx context.Context, tx pgx.Tx) {
	_ = hook()
	_ = tx.Commit(ctx)
}

func Hooked(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	hookThenCommit(ctx, tx)
	http.Get(placed)
}

// The name stands for a savepoint after it is assigned again.

func savepoint(ctx context.Context, tx pgx.Tx) {
	tx, err := tx.Begin(ctx) // savepoint on the same connection
	if err != nil {
		return
	}
	defer tx.Rollback(ctx)
}

func Saved(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	savepoint(ctx, tx)
	http.Get(placed) // unproven
}

// In a loop, a commit in the other arm may have run in an earlier iteration.

func commitOrTell(ctx context.Context, tx pgx.Tx, rows []bool) {
	for _, done := range rows {
		if done {
			_ = tx.Commit(ctx)
		} else {
			http.Get(placed)
		}
	}
}

func OtherArm(ctx context.Context, pool *pgxpool.Pool, rows []bool) {
	tx, _ := pool.Begin(ctx)
	commitOrTell(ctx, tx, rows) // unproven
}

// `starter` runs before the goroutine starts.

func starter() func() {
	_ = mailer.Send()
	return func() {}
}

func Started(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	go starter()() // reported
	_ = commit(ctx, tx)
}

// A `defer` in an immediately called closure runs before later code in the helper, not before
// code inside the closure.

func deferInsideClosureThenGet(ctx context.Context, tx pgx.Tx) {
	func() {
		defer tx.Rollback(ctx)
		_, _ = tx.Exec(ctx, "select 1")
	}()
	http.Get(placed)
}

func DeferInsideClosureThenGet(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	deferInsideClosureThenGet(ctx, tx)
}

func deferInsideClosureWithGet(ctx context.Context, tx pgx.Tx) {
	func() {
		defer tx.Rollback(ctx)
		http.Get(placed)
	}()
}

func DeferInsideClosureWithGet(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	deferInsideClosureWithGet(ctx, tx) // reported
}

// A comment inside a Go argument list does not shift parameter matching.

func finishWithTag(ctx context.Context, tx pgx.Tx, tag string) {
	_ = tag
	_ = tx.Commit(ctx)
}

func CommentBeforeArgDirect(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	finishWithTag(ctx, /* request tx */ tx, "done")
	_, _ = http.Get(placed)
}

func forwardWithComment(ctx context.Context, tx pgx.Tx, tag string) {
	finishWithTag(ctx, /* request tx */ tx, tag)
}

func CommentBeforeArgPassedOn(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	forwardWithComment(ctx, tx, "done")
	_, _ = http.Get(placed)
}

func forwardHeldWithComment(ctx context.Context, tx pgx.Tx, tag string) {
	tellThenCommit(ctx, /* request tx */ tx)
	_ = tag
}

func CommentBeforeArgRequest(ctx context.Context, pool *pgxpool.Pool) {
	tx, _ := pool.Begin(ctx)
	forwardHeldWithComment(ctx, tx, "done") // reported
}
