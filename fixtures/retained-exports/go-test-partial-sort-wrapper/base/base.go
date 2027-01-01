package base

type Partial []int

func (p Partial) Less(i, j int) bool { return p[i] < p[j] }
func (Partial) Orphan()              {}
