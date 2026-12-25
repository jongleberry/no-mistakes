package store

import "context"

// Transfer takes a second connection while it still holds the first.
func (s *Store) Transfer(ctx context.Context) error {
	conn, err := s.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	audit, err := s.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer audit.Release()
	_, err = audit.Exec(ctx, "SELECT 1")
	return err
}

// Cached is quiet: only store.go imports pgxpool, and it does not make Cache a pool.
func (s *Store) Cached(key string) (string, error) {
	return s.cache.Acquire(key)
}
