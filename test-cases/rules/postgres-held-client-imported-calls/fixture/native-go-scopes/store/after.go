package store

import "context"

type gate interface {
	Acquire(ctx context.Context) error
}

type door struct {
	pool gate
}

// Each function takes one connection after a block that has its own s, and
// asks for a second one while it holds the first. This file imports no driver.

func (s *Store) AfterIf(ctx context.Context, open func() door) {
	if s := open(); s.pool != nil {
		_ = s.pool.Acquire(ctx)
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterIfPair(ctx context.Context, open func() (door, bool)) {
	if s, ok := open(); ok {
		_ = s.pool.Acquire(ctx)
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterArm(ctx context.Context, open func() door, wait bool) {
	if wait {
		s := open()
		_ = s.pool.Acquire(ctx)
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterElse(ctx context.Context, open func() door, skip bool) {
	if skip {
		_ = open
	} else {
		var s = open()
		_ = s.pool.Acquire(ctx)
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterSwitch(ctx context.Context, open func() door) {
	switch s := open(); {
	case s.pool != nil:
		_ = s.pool.Acquire(ctx)
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterCase(ctx context.Context, open func() door, kind string) {
	switch kind {
	case "door":
		s := open()
		_ = s.pool.Acquire(ctx)
	default:
		_ = open
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterFor(ctx context.Context, open func() door, next func(door) door) {
	for s := open(); s.pool != nil; s = next(s) {
		_ = s.pool.Acquire(ctx)
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterRange(ctx context.Context, doors []door) {
	for _, s := range doors {
		_ = s.pool.Acquire(ctx)
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterLoopBody(ctx context.Context, open func() door, tries int) {
	for try := 0; try < tries; try++ {
		s := open()
		_ = s.pool.Acquire(ctx)
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterSelect(ctx context.Context, doors chan door) {
	select {
	case s := <-doors:
		_ = s.pool.Acquire(ctx)
	case <-ctx.Done():
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterBlock(ctx context.Context, open func() door) {
	{
		s := open()
		_ = s.pool.Acquire(ctx)
	}
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}

func (s *Store) AfterFunction(ctx context.Context, open func() door) {
	func() {
		s := open()
		_ = s.pool.Acquire(ctx)
	}()
	one, _ := s.pool.Acquire(ctx)
	defer one.Release()
	two, _ := s.pool.Acquire(ctx)
	defer two.Release()
}
