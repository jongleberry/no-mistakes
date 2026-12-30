package runner

import (
	"example.org/crossembed/scores"
	"sort"
)

type byScore struct{ scores.Scores }

func (b byScore) Less(i, j int) bool { return b.Scores[i] < b.Scores[j] }
func (b byScore) Unused() int        { return 0 }

func Run() { sort.Sort(byScore{}) }
