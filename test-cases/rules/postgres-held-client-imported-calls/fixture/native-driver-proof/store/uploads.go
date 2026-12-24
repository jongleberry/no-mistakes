package store

import (
	"context"

	"example.invalid/courier"
)

// Notify calls another service while it holds a connection.
func (u *Uploads) Notify(ctx context.Context) error {
	conn, err := u.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = courier.Send(ctx, "uploaded")
	return err
}

// Count takes a second connection from the pool that shared.go declares.
func Count(ctx context.Context) error {
	conn, err := shared.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = shared.Exec(ctx, "SELECT 1")
	return err
}

// Slot waits for a semaphore, not for a connection.
func (u *Uploads) Slot(ctx context.Context) error {
	return u.slots.Acquire(ctx, 1)
}

type gate interface {
	Acquire(ctx context.Context) error
}

// Local hides the package variable with a parameter.
func Local(ctx context.Context, shared gate) error {
	return shared.Acquire(ctx)
}

// Waiting hides the package variable with a local one.
func Waiting(ctx context.Context, open func() gate) error {
	var shared gate
	shared = open()
	return shared.Acquire(ctx)
}
