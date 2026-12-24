package store

import "context"

func (s *Store) Touch(ctx context.Context) error {
	conn, err := s.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = conn.Exec(ctx, "SELECT 1")
	return err
}

func (s *Store) Record(name string) error {
	return s.history.Begin(name)
}
