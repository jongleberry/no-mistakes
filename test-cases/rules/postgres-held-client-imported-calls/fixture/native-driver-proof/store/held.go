package store

import "context"

// Mixed asks a receiver of an unknown type while it holds a proven connection.
func (s *Store) Mixed(ctx context.Context, key string) error {
	conn, err := s.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = s.cache.Acquire(key)
	return err
}
