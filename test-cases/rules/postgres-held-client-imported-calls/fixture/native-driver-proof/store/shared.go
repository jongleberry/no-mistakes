package store

import (
	"context"

	pg "github.com/jackc/pgx/v5/pgxpool"
	"golang.org/x/sync/semaphore"
)

var shared *pg.Pool

var reports = shared

var primary, _ = pg.New(context.Background(), "postgres://primary.invalid/shop")
var replica, _ = pg.New(context.Background(), "postgres://replica.invalid/shop")

var (
	archive     *pg.Pool
	archiveName string
)

type Uploads struct {
	pool  *pg.Pool
	slots *semaphore.Weighted
}

// Audit uses a struct that can be a pool, in a file with a driver.
func (s *Store) Audit(ctx context.Context) error {
	conn, err := s.ledger.Acquire(ctx)
	if err != nil {
		return err
	}
	conn.Release()
	return nil
}
