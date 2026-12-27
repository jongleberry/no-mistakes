package web

import (
	f "fmt"
	"io"
	"regexp"
	"sort"
	"store"
)

func less(i, j int) bool { return i < j }
func queryLess(i, j int) bool { return store.Query(i, j) }

func process(items []string, reader io.RuneReader) {
	for _, item := range items {
		regexp.MatchReader(item, reader)
		regexp.MatchString(item, item)
		less := queryLess
		sort.Slice(items, less)
		f.Sprintf("%s", item)
		task := func() { store.Query() }
		store.Visit(task)
		store.Visit(item)
	}
}

func register(queryLess int) {
	data := queryLess
	store.Visit(data)
}

func compare(items []string) {
	var less = queryLess
	sort.Slice(items, less)
}

type action func()

func typed() {
	var less action = func() { store.Query() }
	store.Visit(less)
}
