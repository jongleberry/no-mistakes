package caller

import (
	"example.org/revimported/ext"
	"example.org/revimported/util"
	"sort"
)

func Run() { sort.Sort(util.Reverse{ext.Items{2, 1}}) }
