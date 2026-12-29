package dynamic

import "sort"

type scores []int

func (s scores) Len() int           { return len(s) }
func (s scores) Swap(i, j int)      { s[i], s[j] = s[j], s[i] }
func (s scores) Less(i, j int) bool { return s[i] < s[j] }
func order(x sort.Interface)        { sort.Sort(x) }
func rank()                         { order(scores{2, 1}) }
