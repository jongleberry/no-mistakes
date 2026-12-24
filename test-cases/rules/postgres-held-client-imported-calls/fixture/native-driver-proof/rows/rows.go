package rows

import (
	"context"

	"github.com/jackc/pgx/v5"
)

type source interface {
	Acquire(ctx context.Context) (*pgx.Conn, error)
}

func First(ctx context.Context, from source) error {
	conn, err := from.Acquire(ctx)
	if err != nil {
		return err
	}
	return conn.Ping(ctx)
}
