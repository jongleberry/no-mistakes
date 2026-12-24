package store

import "context"

type door struct {
	pool gate
}

// Each function here is quiet: a new variable hides the package variable app.

func HideParameter(ctx context.Context, app door) {
	_ = app.pool.Acquire(ctx)
	_ = app.pool.Acquire(ctx)
}

func HideShort(ctx context.Context, open func() door) {
	app := open()
	_ = app.pool.Acquire(ctx)
	_ = app.pool.Acquire(ctx)
}

func HideTyped(ctx context.Context, open func() door) {
	var app door
	app = open()
	_ = app.pool.Acquire(ctx)
	_ = app.pool.Acquire(ctx)
}

func HideUntyped(ctx context.Context, open func() door) {
	var app = open()
	_ = app.pool.Acquire(ctx)
	_ = app.pool.Acquire(ctx)
}

func HideSecond(ctx context.Context, open func() (string, door)) {
	_, app := open()
	_ = app.pool.Acquire(ctx)
	_ = app.pool.Acquire(ctx)
}

func HidePair(ctx context.Context, open func() door) {
	name, app := "pair", open()
	_ = name
	_ = app.pool.Acquire(ctx)
	_ = app.pool.Acquire(ctx)
}

func HideVarPair(ctx context.Context, open func() (string, door)) {
	var _, app = open()
	_ = app.pool.Acquire(ctx)
	_ = app.pool.Acquire(ctx)
}

func HideRange(ctx context.Context, doors []door) {
	for _, app := range doors {
		_ = app.pool.Acquire(ctx)
		_ = app.pool.Acquire(ctx)
	}
}

func HideReceive(ctx context.Context, doors chan door) {
	select {
	case app := <-doors:
		_ = app.pool.Acquire(ctx)
		_ = app.pool.Acquire(ctx)
	}
}

func pass(ctx context.Context, app door) {
	_ = app.pool.Acquire(ctx)
}

// HideInHelper holds a connection, but the helper uses its own parameter.
func HideInHelper(ctx context.Context, entry door) {
	one, _ := app.pool.Acquire(ctx)
	defer one.Release()
	pass(ctx, entry)
}
