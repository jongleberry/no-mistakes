package util

import "sort"

type Reverse struct{ sort.Interface }

func (r Reverse) Less(i, j int) bool { return r.Interface.Less(j, i) }
func (r Reverse) Unused() int        { return 0 }
