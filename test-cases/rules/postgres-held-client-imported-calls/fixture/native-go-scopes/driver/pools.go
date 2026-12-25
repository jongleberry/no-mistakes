package driver

import (
	"context"

	"github.com/jackc/pgx/v5/pgxpool"
)

type slots interface {
	Acquire(ctx context.Context) (int, error)
}

// Nothing shows whether the new variable is the pool that it hides: the second call is unproven.

func SecondPool(ctx context.Context, pool *pgxpool.Pool, open func() (string, slots)) {
	{
		_, pool := open()
		_, _ = pool.Acquire(ctx)
		_, _ = pool.Acquire(ctx)
	}
}

func SecondPoolVar(ctx context.Context, pool *pgxpool.Pool, open func() (string, slots)) {
	{
		var name, pool = open()
		_ = name
		_, _ = pool.Acquire(ctx)
		_, _ = pool.Acquire(ctx)
	}
}

func ReceivedPool(ctx context.Context, pool *pgxpool.Pool, gates chan slots) {
	select {
	case pool := <-gates:
		_, _ = pool.Acquire(ctx)
		_, _ = pool.Acquire(ctx)
	}
}

// SamePool is reported as a second checkout: the new variable gets the value of the hidden one.
func SamePool(ctx context.Context, pool *pgxpool.Pool) {
	{
		name, pool := "a", pool
		_ = name
		one, _ := pool.Acquire(ctx)
		defer one.Release()
		two, _ := pool.Acquire(ctx)
		defer two.Release()
	}
}
