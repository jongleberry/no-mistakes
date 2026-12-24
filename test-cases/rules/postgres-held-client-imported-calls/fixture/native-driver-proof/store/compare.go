package store

import "context"

// Compare is quiet: shared.go creates two different pools.
func Compare(ctx context.Context) error {
	conn, err := primary.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = replica.Exec(ctx, "SELECT 1")
	return err
}
