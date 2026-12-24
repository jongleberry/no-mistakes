package worker

import (
	"context"

	"example.com/acme/pgxpool"
)

// Drain uses a package that only has the name of the driver.
func Drain(ctx context.Context, group *pgxpool.Group) error {
	return group.Acquire(ctx)
}
