package web

import (
	"sort"
	"store"
)

func read(ids []string) {
	for _, id := range ids {
		_ = len(id)
		_ = cap(id)
		_ = max(1, 2)
		_ = min(1, 2)
	}
}

func rank(groups [][]int) {
	for _, items := range groups {
		sort.Slice(items, store.Less)
		sort.Ints(items)
	}
}
