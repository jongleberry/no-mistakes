package store

import (
	"context"
	"strings"

	"github.com/jackc/pgx/v5/pgxpool"
	"golang.org/x/sync/semaphore"
)

type Record struct {
	Name string
}

type Store struct {
	pool  *pgxpool.Pool
	slots *semaphore.Weighted
}

// Find is quiet: it uses one connection after an inner s.
func (s *Store) Find(ctx context.Context, name string) error {
	if s := strings.TrimSpace(name); s == "" {
		return nil
	}
	conn, err := s.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = conn.Exec(ctx, "SELECT 1")
	return err
}

// FindTwice takes a second connection after an inner s.
func (s *Store) FindTwice(ctx context.Context, name string) error {
	if s := strings.TrimSpace(name); s == "" {
		return nil
	}
	conn, err := s.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = s.pool.Exec(ctx, "SELECT 1")
	return err
}

// Save takes a second connection after a loop with its own s.
func (s *Store) Save(ctx context.Context, records []Record, check func(string)) error {
	for _, s := range records {
		check(s.Name)
	}
	conn, err := s.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = s.pool.Exec(ctx, "SELECT 1")
	return err
}

// Wait is quiet: after the loop, s.slots is the semaphore again.
func (s *Store) Wait(ctx context.Context, records []Record, check func(string)) error {
	for _, s := range records {
		check(s.Name)
	}
	return s.slots.Acquire(ctx, 1)
}

// Each is quiet: every store gives its connection back.
func (s *Store) Each(ctx context.Context, stores []*Store) error {
	for _, s := range stores {
		conn, err := s.pool.Acquire(ctx)
		if err != nil {
			return err
		}
		conn.Release()
	}
	return nil
}

// EachTwice takes a second connection from the store of the loop.
func (s *Store) EachTwice(ctx context.Context, stores []*Store) error {
	for _, s := range stores {
		conn, err := s.pool.Acquire(ctx)
		if err != nil {
			return err
		}
		_, err = s.pool.Exec(ctx, "SELECT 1")
		conn.Release()
		if err != nil {
			return err
		}
	}
	return nil
}

// Drain is quiet: the pools of the loop hide the parameter.
func Drain(ctx context.Context, pool *pgxpool.Pool, pools []*pgxpool.Pool) error {
	for _, pool := range pools {
		conn, err := pool.Acquire(ctx)
		if err != nil {
			return err
		}
		conn.Release()
	}
	return pool.Ping(ctx)
}

// Fallback takes a second connection after an inner pool.
func Fallback(ctx context.Context, pool *pgxpool.Pool, size func() int) error {
	if pool := size(); pool == 0 {
		return nil
	}
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = pool.Exec(ctx, "SELECT 1")
	return err
}

// Audit takes a second connection from its own pool in a deferred function.
func Audit(ctx context.Context, pool *pgxpool.Pool, enabled bool) {
	if enabled {
		pool, _ := pgxpool.New(ctx, "postgres://audit.invalid/shop")
		conn, _ := pool.Acquire(ctx)
		defer func() {
			_, _ = pool.Exec(ctx, "SELECT 1")
			conn.Release()
		}()
	}
	_ = pool.Ping(ctx)
}

// Unknown is reported: nothing shows the type of its s.
func Unknown(ctx context.Context, open func() (*Store, error)) error {
	s, err := open()
	if err != nil {
		return err
	}
	if s := (&Store{}); s.slots == nil {
		return nil
	}
	conn, err := s.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	conn.Release()
	return nil
}
