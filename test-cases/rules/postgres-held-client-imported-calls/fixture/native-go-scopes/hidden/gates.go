package hidden

import "context"

type gate interface {
	Acquire(ctx context.Context) error
}

// Calls on a hidden pool, which is a gate, are quiet. AfterRange alone is reported: it takes two
// connections from the package variable after its loop.

func Range(ctx context.Context, gates []gate) {
	for _, pool := range gates {
		_ = pool.Acquire(ctx)
		_ = pool.Acquire(ctx)
	}
}

func Receive(ctx context.Context, gates chan gate) {
	select {
	case pool := <-gates:
		_ = pool.Acquire(ctx)
		_ = pool.Acquire(ctx)
	}
}

func Second(ctx context.Context, open func() (string, gate)) {
	_, pool := open()
	_ = pool.Acquire(ctx)
	_ = pool.Acquire(ctx)
}

// AfterRange takes two connections from the package variable after the loop.
func AfterRange(ctx context.Context, gates []gate) {
	for _, pool := range gates {
		_ = pool.Acquire(ctx)
	}
	one, _ := pool.Acquire(ctx)
	defer one.Release()
	two, _ := pool.Acquire(ctx)
	defer two.Release()
}
