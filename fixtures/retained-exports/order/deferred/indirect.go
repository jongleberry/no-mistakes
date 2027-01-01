package deferred

import "sort"

type samples []int

func (a samples) Len() int           { return len(a) }
func (a samples) Swap(i, j int)      { a[i], a[j] = a[j], a[i] }
func (a samples) Less(i, j int) bool { return a[i] < a[j] }
func arrange(read func() samples)    { sort.Sort(read()) }
