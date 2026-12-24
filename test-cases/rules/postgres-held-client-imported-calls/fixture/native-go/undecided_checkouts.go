// Deferred calls that run after a checkout that may have failed or ended already.
package orders

import (
	"context"
	"time"

	"example.invalid/courier"
	"example.invalid/metrics"
	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
)

func rollback(ctx context.Context, tx pgx.Tx) { _ = tx.Rollback(ctx) }

func helperRollsBackClean(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx)
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer rollback(ctx, tx)
	if _, err := tx.Exec(ctx, "select 1"); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func methodRollsBackClean(ctx context.Context, pool *pgxpool.Pool, s *store) error {
	defer courier.Send(ctx)
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer s.finish(ctx, tx, &err)
	_, err = tx.Exec(ctx, "select 1")
	return err
}

func measuredCheckoutClean(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx)
	start := time.Now()
	conn, err := pool.Acquire(ctx)
	metrics.Observe(time.Since(start))
	if err != nil {
		return err
	}
	defer conn.Release()
	return nil
}

func declaredCheckoutClean(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx)
	var conn, err = pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	return nil
}

func wrappedErrorClean(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx)
	conn, err := pool.Acquire(ctx)
	err = metrics.Wrap(err)
	if err != nil {
		return err
	}
	defer conn.Release()
	return nil
}

func combinedCheckClean(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx)
	conn, err := pool.Acquire(ctx)
	if err != nil || conn == nil {
		return err
	}
	defer conn.Release()
	return nil
}

func switchedCheckClean(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx)
	conn, err := pool.Acquire(ctx)
	switch {
	case err != nil:
		return err
	}
	defer conn.Release()
	return nil
}

func retriedCheckoutClean(ctx context.Context, pool *pgxpool.Pool, primary *pgxpool.Pool) error {
	defer courier.Send(ctx)
	conn, err := primary.Acquire(ctx)
	if err != nil {
		conn, err = pool.Acquire(ctx)
	}
	if err != nil {
		return err
	}
	defer conn.Release()
	return nil
}

func leftOpenOnQueryError(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx) // reported: external-call
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	_, err = tx.Exec(ctx, "select 1")
	if err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func leftOpenOnInnerError(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx) // reported: external-call
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	if _, err := tx.Exec(ctx, "select 1"); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func callAfterMeasuredCheckout(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	metrics.Observe(0)
	if err != nil {
		// Nothing is held here. The rule cannot tell, because another statement comes first.
		courier.Send(ctx) // reported: external-call
		return err
	}
	courier.Send(ctx) // reported: external-call
	conn.Release()
	return nil
}

func callAfterCombinedCheck(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil || conn == nil {
		courier.Send(ctx) // reported: external-call
		return err
	}
	conn.Release()
	return nil
}

func callAfterHelper(ctx context.Context, pool *pgxpool.Pool) error {
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	rollback(ctx, tx)
	courier.Send(ctx) // reported: external-call
	return nil
}

// main: reported, because the received error says nothing about the checkout.
func callAfterReceivedError(ctx context.Context, pool *pgxpool.Pool, done chan error) {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return
	}
	defer conn.Release()
	select {
	case err = <-done:
	case <-ctx.Done():
		return
	}
	if err != nil {
		courier.Send(ctx) // reported: external-call
	}
}

// main: reported.
func callAfterErrorPointer(ctx context.Context, pool *pgxpool.Pool) {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return
	}
	defer conn.Release()
	work(ctx, conn, &err)
	if err != nil {
		courier.Send(ctx) // reported: external-call
	}
}

// main: quiet.
func callAfterReleaseClean(ctx context.Context, pool *pgxpool.Pool, done chan error) {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return
	}
	conn.Release()
	select {
	case err = <-done:
	case <-ctx.Done():
		return
	}
	if err != nil {
		courier.Send(ctx)
	}
}
