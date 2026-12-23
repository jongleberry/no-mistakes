package orders

import (
	"context"
	"database/sql"
	"errors"
	"fmt"

	"example.invalid/courier"
	"github.com/jackc/pgx/v5/pgxpool"
)

// A deferred rollback that runs on an error ends the hold when the return sets that error.

func rollbackOnErrorClean(ctx context.Context, pool *pgxpool.Pool) (err error) {
	defer courier.Send(ctx)
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() {
		if err != nil {
			_ = tx.Rollback(ctx)
		}
	}()
	if _, err = tx.Exec(ctx, "select 1"); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func bareReturnClean(ctx context.Context, pool *pgxpool.Pool) (err error) {
	defer courier.Send(ctx)
	tx, err := pool.Begin(ctx)
	if err != nil {
		return
	}
	defer func() {
		if err != nil {
			_ = tx.Rollback(ctx)
		}
	}()
	_, err = tx.Exec(ctx, "select 1")
	if err != nil && !errors.Is(err, sql.ErrNoRows) {
		return
	}
	return tx.Commit(ctx)
}

func errorValuesClean(ctx context.Context, pool *pgxpool.Pool, id int) (count int, err error) {
	defer courier.Send(ctx)
	tx, err := pool.Begin(ctx)
	if err != nil {
		return 0, err
	}
	defer func() {
		if err != nil {
			_ = tx.Rollback(ctx)
		}
	}()
	if id == 0 {
		return 0, errors.New("empty")
	}
	if id == 1 {
		return 0, sql.ErrNoRows
	}
	if _, err := tx.Exec(ctx, "select 1"); err != nil {
		return 0, fmt.Errorf("insert: %w", err)
	}
	return 1, tx.Commit(ctx)
}

func unnamedResultClean(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx)
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() {
		if err != nil {
			_ = tx.Rollback(ctx)
		}
	}()
	_, err = tx.Exec(ctx, "select 1")
	if err != nil {
		return fmt.Errorf("insert: %w", err)
	}
	return tx.Commit(ctx)
}

func returnsNil(ctx context.Context, pool *pgxpool.Pool) (err error) {
	defer courier.Send(ctx) // reported: external-call
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() {
		if err != nil {
			_ = tx.Rollback(ctx)
		}
	}()
	_, err = tx.Exec(ctx, "select 1")
	if err != nil {
		return nil
	}
	return tx.Commit(ctx)
}

func uncheckedError(ctx context.Context, pool *pgxpool.Pool) (err error) {
	defer courier.Send(ctx) // reported: external-call
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() {
		if err != nil {
			_ = tx.Rollback(ctx)
		}
	}()
	_, err = tx.Exec(ctx, "select 1")
	return err
}

// The deferred function reads the outer err, which stays nil.
func shadowedInIf(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx) // reported: external-call
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() {
		if err != nil {
			_ = tx.Rollback(ctx)
		}
	}()
	if _, err := tx.Exec(ctx, "select 1"); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func shadowedInLoop(ctx context.Context, pool *pgxpool.Pool, ids []int) error {
	defer courier.Send(ctx) // reported: external-call
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() {
		if err != nil {
			_ = tx.Rollback(ctx)
		}
	}()
	for range ids {
		_, err := tx.Exec(ctx, "select 1")
		if err != nil {
			return err
		}
	}
	return tx.Commit(ctx)
}
