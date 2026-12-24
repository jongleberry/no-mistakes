package worker

import "context"

type Limiter interface {
	Acquire(ctx context.Context) (func(), error)
}

type Server struct {
	limiter Limiter
}

func (s *Server) Run(ctx context.Context) error {
	release, err := s.limiter.Acquire(ctx)
	if err != nil {
		return err
	}
	defer release()
	return nil
}
