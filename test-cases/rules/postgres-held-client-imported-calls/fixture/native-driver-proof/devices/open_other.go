//go:build !linux

package devices

import "context"

type memory interface {
	Acquire(ctx context.Context) (func(), error)
}

type Registry struct {
	source memory
	name   string
	log    logger
}

// Reserve is quiet: the struct in this file has no pool.
func (r *Registry) Reserve(ctx context.Context) error {
	release, err := r.source.Acquire(ctx)
	if err != nil {
		return err
	}
	defer release()
	_, err = r.source.Acquire(ctx)
	return err
}
