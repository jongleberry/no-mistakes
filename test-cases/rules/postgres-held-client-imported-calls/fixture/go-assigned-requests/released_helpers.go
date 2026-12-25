package notify

import (
	"context"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
)

func commit(ctx context.Context, tx pgx.Tx) error {
	return tx.Commit(ctx)
}

func giveBack(conn *pgxpool.Conn) {
	conn.Release()
}

func finishOrder(ctx context.Context, tx pgx.Tx) error {
	if err := commit(ctx, tx); err != nil {
		return err
	}
	return nil
}

func saveAndCommit(ctx context.Context, tx pgx.Tx) error {
	defer tx.Rollback(ctx)
	_, err := tx.Exec(ctx, "update orders set shipped = true")
	return err
}

func insert(ctx context.Context, tx pgx.Tx) error {
	_, err := tx.Exec(ctx, "insert into events default values")
	return err
}

func commitWhen(ctx context.Context, tx pgx.Tx, done bool) {
	if done {
		tx.Commit(ctx)
	}
}

func commitUnless(ctx context.Context, tx pgx.Tx, empty bool) error {
	if empty {
		return nil
	}
	return tx.Commit(ctx)
}

type unit struct{ tx pgx.Tx }

func keep(u *unit, tx pgx.Tx) {
	u.tx = tx
}
