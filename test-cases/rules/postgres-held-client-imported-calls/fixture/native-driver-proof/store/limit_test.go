package store_test

import "context"

type limiter interface {
	Acquire(ctx context.Context) error
}

// This external test package does not import a driver itself.
func hold(ctx context.Context, limit limiter) error {
	return limit.Acquire(ctx)
}
