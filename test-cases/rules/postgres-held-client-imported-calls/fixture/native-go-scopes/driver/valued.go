package driver

import (
	"context"

	"github.com/jackc/pgx/v5/pgxpool"
)

type Cache struct {
	pool *pgxpool.Pool
}

// A new variable with a value does not have the fields of the one it hides. In each
// function down to Kept, the two calls on the inner s are not a second checkout.

func Assigned(ctx context.Context, cache *pgxpool.Pool, pick func() *Store, ready bool) {
	s := &Cache{pool: cache}
	if ready {
		s := pick()
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
	_ = s
}

func Declared(ctx context.Context, s *Cache, pick func() *Store) {
	{
		var s = pick()
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func SecondName(ctx context.Context, s *Cache, open func() (string, *Store)) {
	{
		_, s := open()
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func Together(ctx context.Context, s *Cache, pick func() *Store) {
	{
		name, s := "a", pick()
		_ = name
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func Received(ctx context.Context, s *Cache, stores chan *Store) {
	select {
	case s := <-stores:
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func Deferred(ctx context.Context, s *Cache, pick func() *Store) {
	defer func(s *Store) {
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}(pick())
}

// Kept takes two connections from one pool: a copy and a declared type show the field.
func Kept(ctx context.Context, s *Cache, build func() *Cache) {
	{
		s := s
		one, _ := s.pool.Acquire(ctx)
		defer one.Release()
		two, _ := s.pool.Acquire(ctx)
		defer two.Release()
	}
	{
		var s *Cache = build()
		one, _ := s.pool.Acquire(ctx)
		defer one.Release()
		two, _ := s.pool.Acquire(ctx)
		defer two.Release()
	}
	defer func(s *Cache) {
		one, _ := s.pool.Acquire(ctx)
		defer one.Release()
		two, _ := s.pool.Acquire(ctx)
		defer two.Release()
	}(build())
}
