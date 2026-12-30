package app

import (
	"example.org/revimported/util"
	"sort"
)

type people []string

func (p people) Len() int           { return len(p) }
func (p people) Swap(i, j int)      { p[i], p[j] = p[j], p[i] }
func (p people) Less(i, j int) bool { return p[i] < p[j] }
func (p people) Unused() int        { return 0 }

func Order(p people) { sort.Sort(util.Reverse{p}) }
