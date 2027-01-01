package base

// Parser-only case. Go disallows methods on a defined pointer type.
type Pointer *int

func (Pointer) Receive([]int) {}
