package roster

import "sort"

type people []string

func (p people) Len() int      { return len(p) }
func (p people) Swap(i, j int) { p[i], p[j] = p[j], p[i] }

type byName struct{ people }

func (b byName) Less(i, j int) bool { return b.people[i] < b.people[j] }
func (b byName) Unused() int        { return 0 }

func orderByName(p people) { sort.Sort(byName{p}) }
