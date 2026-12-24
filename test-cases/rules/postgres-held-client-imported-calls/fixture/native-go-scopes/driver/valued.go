package driver

import (
	"context"

	"github.com/jackc/pgx/v5/pgxpool"
	"golang.org/x/sync/semaphore"
)

type Cache struct {
	pool *pgxpool.Pool
}

// The pool of a Limits is no database pool.
type Limits struct {
	pool *semaphore.Weighted
}

// A new variable with a value does not have the fields of the one it hides. In each
// function down to Kept, the two calls on the inner s are not a second checkout.

func Assigned(ctx context.Context, cache *pgxpool.Pool, pick func() *Limits, ready bool) {
	s := &Cache{pool: cache}
	if ready {
		s := pick()
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
	_ = s
}

func Declared(ctx context.Context, s *Cache, pick func() *Limits) {
	{
		var s = pick()
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func SecondName(ctx context.Context, s *Cache, open func() (string, *Limits)) {
	{
		_, s := open()
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func Together(ctx context.Context, s *Cache, pick func() *Limits) {
	{
		name, s := "a", pick()
		_ = name
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func Received(ctx context.Context, s *Cache, stores chan *Limits) {
	select {
	case s := <-stores:
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func Deferred(ctx context.Context, s *Cache, pick func() *Limits) {
	defer func(s *Limits) {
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
