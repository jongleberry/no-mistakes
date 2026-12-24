package driver

import (
	"context"

	"github.com/jackc/pgx/v5/pgxpool"
	"golang.org/x/sync/semaphore"
)

type Store struct {
	pool  *pgxpool.Pool
	slots *semaphore.Weighted
}

type gate interface {
	Acquire(ctx context.Context) error
}

var shared *pgxpool.Pool

// This file uses a driver, so a new variable of unknown type is read like the one it hides.

// Typed is quiet: it makes one call.
func Typed(ctx context.Context, load func(*gate)) error {
	var shared gate
	load(&shared)
	return shared.Acquire(ctx)
}

// Pair is quiet: it takes one connection.
func Pair(ctx context.Context, open func() (string, *pgxpool.Pool)) {
	_, shared := open()
	conn, _ := shared.Acquire(ctx)
	conn.Release()
}

// Slots is quiet: the inner s has a semaphore too.
func (s *Store) Slots(ctx context.Context, stores []*Store) {
	conn, _ := s.pool.Acquire(ctx)
	defer conn.Release()
	for _, s := range stores {
		_ = s.slots.Acquire(ctx, 1)
	}
}

// Rows is quiet: the inner conn is a connection too.
func Rows(ctx context.Context, conns []*pgxpool.Conn) {
	conn, _ := shared.Acquire(ctx)
	defer conn.Release()
	for _, conn := range conns {
		_, _ = conn.Exec(ctx, "SELECT 1")
	}
}

// Switch is quiet: each pool gives its connection back.
func Switch(ctx context.Context, pool *pgxpool.Pool, value any) error {
	switch pool := value.(type) {
	case *pgxpool.Pool:
		conn, _ := pool.Acquire(ctx)
		conn.Release()
	}
	return pool.Ping(ctx)
}

// Two is quiet: each block releases its own conn.
func Two(ctx context.Context, first, second *pgxpool.Pool) {
	conn, _ := first.Acquire(ctx)
	{
		conn, _ := second.Acquire(ctx)
		conn.Release()
	}
	conn.Release()
	_, _ = first.Exec(ctx, "SELECT 1")
}

// Through is quiet: the kind of the first case ends before the next one.
func Through(ctx context.Context, pool *pgxpool.Pool, kind int) {
	conn, _ := pool.Acquire(ctx)
	switch kind {
	case 1:
		conn := kind
		_ = conn
		fallthrough
	default:
		conn.Release()
	}
	_, _ = pool.Exec(ctx, "SELECT 1")
}

// Others asks a pool of the loop for a second connection, which may be the same pool.
func Others(ctx context.Context, pool *pgxpool.Pool, pools []*pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	defer conn.Release()
	for _, pool := range pools {
		_, _ = pool.Exec(ctx, "SELECT 1")
	}
}

func warm(ctx context.Context, pool *pgxpool.Pool, pools []*pgxpool.Pool) {
	for _, pool := range pools {
		_, _ = pool.Exec(ctx, "SELECT 1")
	}
}

// Helped holds a connection while the helper uses the pools of its loop.
func Helped(ctx context.Context, pool *pgxpool.Pool, pools []*pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	defer conn.Release()
	warm(ctx, pool, pools)
}
