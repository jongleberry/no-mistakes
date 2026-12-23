package store

import (
	pg "github.com/jackc/pgx/v5/pgxpool"
	"golang.org/x/sync/semaphore"
)

var shared *pg.Pool

type Uploads struct {
	pool  *pg.Pool
	slots *semaphore.Weighted
}
