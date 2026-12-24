package store

import (
	"sync"

	"github.com/jackc/pgx/v5/pgxpool"
)

type Store struct {
	pool    *pgxpool.Pool
	mu      sync.Mutex
	cache   Cache
	history *History
	ledger  *Ledger
}

// Ledger has the methods of the pool it embeds.
type Ledger struct {
	*pgxpool.Pool
}

type Cache interface {
	Acquire(key string) (string, error)
}

func New(pool *pgxpool.Pool, cache Cache) *Store {
	return &Store{pool: pool, cache: cache, history: &History{}}
}
