package runner

import (
	"example.org/crosssort/scores"
	"sort"
)

func Run() { sort.Sort(scores.Scores{2, 1}) }
