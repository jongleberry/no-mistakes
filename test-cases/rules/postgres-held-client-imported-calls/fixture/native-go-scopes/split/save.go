package split

import "context"

// Save takes a second connection. The struct has a type parameter.
func (r *Repo[T]) Save(ctx context.Context) error {
	conn, err := r.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = r.pool.Exec(ctx, "SELECT 1")
	return err
}

// Load is quiet: it uses one connection.
func Load(ctx context.Context, r *Repo[string]) error {
	conn, err := r.pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = conn.Exec(ctx, "SELECT 1")
	return err
}

// Build takes a second connection from the value of a literal.
func Build(ctx context.Context) {
	r := &Repo[int]{}
	one, _ := r.pool.Acquire(ctx)
	defer one.Release()
	two, _ := r.pool.Acquire(ctx)
	defer two.Release()
}
