package store

import "context"

// Archive takes a second connection from a pool that shared.go declares in a group.
func Archive(ctx context.Context) error {
	from, err := archive.Acquire(ctx)
	if err != nil {
		return err
	}
	defer from.Release()
	to, err := archive.Acquire(ctx)
	if err != nil {
		return err
	}
	defer to.Release()
	return nil
}

// Queued is quiet: the group in the function hides the package variable.
func Queued(ctx context.Context, open func() gate) error {
	var (
		archive gate
		err     error
	)
	archive = open()
	if err = archive.Acquire(ctx); err != nil {
		return err
	}
	return archive.Acquire(ctx)
}
