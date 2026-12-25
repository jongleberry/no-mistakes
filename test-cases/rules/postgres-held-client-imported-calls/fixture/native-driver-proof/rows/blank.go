package rows

import (
	"context"

	_ "embed"
	_ "github.com/lib/pq"
)

type queue interface {
	Acquire(ctx context.Context) error
}

// Next is reported: the driver counts although another blank import is above it.
func Next(ctx context.Context, from queue) error {
	return from.Acquire(ctx)
}
