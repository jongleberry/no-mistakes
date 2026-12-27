package store

import (
	"context"
	"strings"

	"github.com/jackc/pgx/v5"
)

func Copy(ctx context.Context, tx pgx.Tx, data string) error {
	_, err := tx.Conn().PgConn().CopyFrom(ctx, strings.NewReader(data), "COPY items FROM STDIN")
	return err
}

type unit struct{ tx pgx.Tx }

func (u unit) connection() *pgx.Conn {
	return u.tx.Conn()
}

func savepoint(ctx context.Context, tx pgx.Tx) error {
	nested, err := tx.Begin(ctx)
	if err != nil {
		return err
	}
	defer nested.Rollback(ctx)
	_ = nested.Conn()
	inner, err := nested.Begin(ctx)
	if err != nil {
		return err
	}
	_ = inner.Conn()
	return inner.Rollback(ctx)
}
