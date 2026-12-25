package notify

import (
	"context"
	"errors"
	"log"
	"net/http"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"example.invalid/mailer"
)

func withRetry(ctx context.Context, fn func() error) error {
	return fn()
}

func (u *unit) Commit(ctx context.Context) error {
	return u.tx.Commit(ctx)
}

type errDetail struct{}

func (*errDetail) Error() string { return "detail" }

// Closures that capture and may release a checked-out connection.

func ClosureRetryCommit(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	if err := withRetry(ctx, func() error {
		return tx.Commit(ctx)
	}); err != nil {
		return err
	}
	resp, err := http.Get(undecidedURL) // unproven
	if err == nil {
		_ = resp.Body.Close()
	}
	http.Get(undecidedURL) // unproven
	return nil
}

func ClosureLocalDoneCommit(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	done := func() error {
		return tx.Commit(ctx)
	}
	if err := done(); err != nil {
		return err
	}
	resp, err := http.Get(undecidedURL) // unproven
	if err == nil {
		_ = resp.Body.Close()
	}
	return nil
}

func ClosureIifeCommit(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	if err := func() error {
		return tx.Commit(ctx)
	}(); err != nil {
		return err
	}
	resp, err := http.Get(undecidedURL)
	if err == nil {
		_ = resp.Body.Close()
	}
	return nil
}

func ClosureQueryOnlyStillHeld(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer tx.Rollback(ctx)
	_ = withRetry(ctx, func() error {
		_, err := tx.Exec(ctx, "select 1")
		return err
	})
	_, _ = http.Get(undecidedURL) // reported
	return nil
}

func ClosureShadowedParamStillHeld(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer tx.Rollback(ctx)
	_ = func(tx pgx.Tx) error {
		return tx.Commit(ctx)
	}
	_, _ = http.Get(undecidedURL) // reported
	return nil
}

// Connections stored into a struct field or composite literal before release.

func FieldAssignThenFieldCommit(ctx context.Context, pool *pgxpool.Pool, u *unit) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	u.tx = tx
	if err := u.tx.Commit(ctx); err != nil {
		return err
	}
	resp, err := http.Get(undecidedURL) // unproven
	if err == nil {
		_ = resp.Body.Close()
	}
	return nil
}

func StructLiteralThenMethodCommit(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	u := &unit{tx: tx}
	if err := u.Commit(ctx); err != nil {
		return err
	}
	resp, err := http.Get(undecidedURL) // unproven
	if err == nil {
		_ = resp.Body.Close()
	}
	return nil
}

func FieldAssignThenDirectCommit(ctx context.Context, pool *pgxpool.Pool, u *unit) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	u.tx = tx
	if err := tx.Commit(ctx); err != nil {
		return err
	}
	resp, err := http.Get(undecidedURL)
	if err == nil {
		_ = resp.Body.Close()
	}
	return nil
}

func BlankDiscardStillHeld(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer tx.Rollback(ctx)
	_ = tx
	_, _ = http.Get(undecidedURL) // reported
	return nil
}

func StructKeyNameStillHeld(ctx context.Context, pool *pgxpool.Pool, other pgx.Tx) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer tx.Rollback(ctx)
	_ = &unit{tx: other}
	_, _ = http.Get(undecidedURL) // reported
	return nil
}

// Switch statements on the checkout error.

func SwitchErrAfterCaseNil(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	switch err {
	case nil:
		defer conn.Release()
		return nil
	case context.DeadlineExceeded:
		resp, _ := http.Get(undecidedURL)
		_ = resp
		return err
	default:
		resp, _ := http.Get(undecidedURL)
		_ = resp
		return err
	}
}

func SwitchErrBeforeCaseNil(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	switch err {
	case context.DeadlineExceeded:
		_, _ = http.Get(undecidedURL) // unproven
		return err
	case nil:
		defer conn.Release()
		_, _ = http.Get(undecidedURL) // reported
		return nil
	default:
		_, _ = http.Get(undecidedURL)
		return err
	}
}

func SwitchErrNonAdjacent(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	log.Println("acquired")
	switch err {
	case nil:
		defer conn.Release()
		return nil
	case context.DeadlineExceeded:
		_, _ = http.Get(undecidedURL) // unproven
		return err
	default:
		_, _ = http.Get(undecidedURL) // unproven
		return err
	}
}

func SwitchTaglessErrCases(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	switch {
	case err != nil:
		_, _ = http.Get(undecidedURL)
		return err
	case errors.Is(err, context.DeadlineExceeded):
		_, _ = http.Get(undecidedURL) // unproven
		return err
	default:
		defer conn.Release()
		_, _ = http.Get(undecidedURL) // reported
		return nil
	}
}

func SwitchTypeOnErr(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	switch err.(type) {
	case nil:
		defer conn.Release()
		return nil
	case *errDetail:
		_, _ = http.Get(undecidedURL)
		return err
	default:
		_, _ = http.Get(undecidedURL)
		return err
	}
}

func SwitchTaglessCaseErrNilDeferred(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	switch {
	case err == nil:
	default:
		return err
	}
	defer conn.Release()
	defer mailer.Send() // reported
	return nil
}

// Deferred pool queries and external calls still run while a stored or captured connection is held.

func FieldAssignWithDeferredPoolQuery(ctx context.Context, pool *pgxpool.Pool, u *unit) error {
	tx, _ := pool.Begin(ctx)
	defer tx.Rollback(ctx)
	defer pool.Exec(ctx, "select 1") // reported
	u.tx = tx
	return nil
}

func FieldAssignWithDeferredExternal(ctx context.Context, pool *pgxpool.Pool, u *unit) error {
	tx, _ := pool.Begin(ctx)
	defer tx.Rollback(ctx)
	defer mailer.Send() // reported
	u.tx = tx
	return nil
}

func StructLiteralWithDeferredPoolQuery(ctx context.Context, pool *pgxpool.Pool) error {
	tx, _ := pool.Begin(ctx)
	defer tx.Rollback(ctx)
	defer pool.Exec(ctx, "select 1") // reported
	_ = &unit{tx: tx}
	return nil
}

func StructLiteralWithDeferredExternal(ctx context.Context, pool *pgxpool.Pool) error {
	tx, _ := pool.Begin(ctx)
	defer tx.Rollback(ctx)
	defer mailer.Send() // reported
	_ = &unit{tx: tx}
	return nil
}

func ClosureCaptureWithDeferredPoolQuery(ctx context.Context, pool *pgxpool.Pool) error {
	tx, _ := pool.Begin(ctx)
	defer tx.Rollback(ctx)
	defer pool.Exec(ctx, "select 1") // reported
	_ = func() error { return tx.Commit(ctx) }
	return nil
}

func ClosureCaptureWithDeferredExternal(ctx context.Context, pool *pgxpool.Pool) error {
	tx, _ := pool.Begin(ctx)
	defer tx.Rollback(ctx)
	defer mailer.Send() // reported
	_ = func() error { return tx.Commit(ctx) }
	return nil
}

func ClosureSelectReceiveShadowedStillHeld(ctx context.Context, pool *pgxpool.Pool, ch <-chan pgx.Tx) error {
	tx, _ := pool.Begin(ctx)
	defer tx.Rollback(ctx)
	_ = func() error {
		select {
		case tx := <-ch:
			return tx.Commit(ctx)
		default:
			return nil
		}
	}
	_, _ = http.Get(undecidedURL) // reported
	return nil
}

type literalResult struct {
	rows any
}

func loadLiteral(resp *http.Response, err error) any {
	return resp
}

func CompositeLiteralCommentBeforeCall(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer tx.Rollback(ctx)
	_ = literalResult{rows: /* cached */ loadLiteral(http.Get(undecidedURL))} // reported
	return nil
}

func CompositeLiteralCommentBeforeHeldConn(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	u := &unit{tx: /* owner */ tx}
	if err := u.Commit(ctx); err != nil {
		return err
	}
	resp, err := http.Get(undecidedURL) // unproven
	if err == nil {
		_ = resp.Body.Close()
	}
	return nil
}

func SwitchTypeCaseNilDeferred(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	switch err.(type) {
	case nil:
	default:
		return err
	}
	defer conn.Release()
	defer mailer.Send() // reported
	return nil
}
