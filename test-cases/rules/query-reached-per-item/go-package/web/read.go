package web

import (
	"encoding/json"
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

func encode(items []any) {
	for _, item := range items {
		json.Marshal(item)
		json.Valid([]byte("{}"))
	}
}
