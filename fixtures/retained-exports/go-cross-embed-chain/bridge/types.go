package bridge

type local struct{}

func (local) Local() int { return 0 }

type Bridge[T any] struct{ local }
