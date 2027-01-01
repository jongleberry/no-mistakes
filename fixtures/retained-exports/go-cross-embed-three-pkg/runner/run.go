package runner

import (
	"example.org/crossembed3/wrap"
	"sort"
)

func Run() { sort.Sort(wrap.ByScore{}) }
