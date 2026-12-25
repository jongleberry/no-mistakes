package store

import "context"

// Each function here takes a second connection. This file imports no driver.

// CopyApp uses a field of a package variable.
func CopyApp(ctx context.Context) {
	one, _ := app.pool.Acquire(ctx)
	defer one.Release()
	two, _ := app.pool.Acquire(ctx)
	defer two.Release()
}

// CopyFallback uses a package variable whose value shows the type.
func CopyFallback(ctx context.Context) {
	one, _ := fallback.pool.Acquire(ctx)
	defer one.Release()
	two, _ := fallback.pool.Acquire(ctx)
	defer two.Release()
}

// CopyBackup uses a package variable with a type and a value from another package.
func CopyBackup(ctx context.Context) {
	one, _ := backup.Acquire(ctx)
	defer one.Release()
	two, _ := backup.Acquire(ctx)
	defer two.Release()
}

// CopyBuilt uses a local variable that a literal creates.
func CopyBuilt(ctx context.Context, cache Cache) {
	s := &Store{cache: cache}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

// CopyZero uses a local variable with a declared type.
func CopyZero(ctx context.Context) {
	var s Store
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

// CopyAlias reaches one pool through two names.
func CopyAlias(ctx context.Context) {
	current := app
	one, _ := app.pool.Acquire(ctx)
	defer one.Release()
	two, _ := current.pool.Acquire(ctx)
	defer two.Release()
}

// CopyPair declares two variables at once.
func CopyPair(ctx context.Context) {
	current, name := app, "pair"
	_ = name
	one, _ := app.pool.Acquire(ctx)
	defer one.Release()
	two, _ := current.pool.Acquire(ctx)
	defer two.Release()
}

// CopySelf declares the name again with its own value.
func CopySelf(ctx context.Context) {
	app := app
	one, _ := app.pool.Acquire(ctx)
	defer one.Release()
	two, _ := app.pool.Acquire(ctx)
	defer two.Release()
}

// CopyNamed assigns to its parameter: `:=` declares only err.
func CopyNamed(ctx context.Context, a *App) {
	a, err := a.named("copy")
	_ = err
	one, _ := a.pool.Acquire(ctx)
	defer one.Release()
	two, _ := a.pool.Acquire(ctx)
	defer two.Release()
}

// CopyDefault keeps the type of its parameter.
func CopyDefault(ctx context.Context, a *App) {
	if a == nil {
		a = app
	}
	one, _ := a.pool.Acquire(ctx)
	defer one.Release()
	two, _ := a.pool.Acquire(ctx)
	defer two.Release()
}

func count(ctx context.Context) {
	_, _ = app.pool.Exec(ctx, "SELECT 1")
}

// CopyHelper calls a function that uses the same package variable.
func CopyHelper(ctx context.Context) {
	one, _ := app.pool.Acquire(ctx)
	defer one.Release()
	count(ctx)
}
