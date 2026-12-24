package devices

import "context"

type logger interface {
	Print(message string)
}

// Scan takes a second connection in the Linux build.
func (r *Registry) Scan(ctx context.Context) error {
	conn, err := r.source.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = r.source.Acquire(ctx)
	return err
}
