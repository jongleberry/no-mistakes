package local

import (
	"example.org/revlocal/ext"
	"sort"
)

type reverse struct{ sort.Interface }

func (r reverse) Less(i, j int) bool { return r.Interface.Less(j, i) }
func (r reverse) Unused() int        { return 0 }

func Order(p people) {
	sort.Sort(reverse{p})
	sort.Sort(reverse{ext.Items{2, 1}})
}
