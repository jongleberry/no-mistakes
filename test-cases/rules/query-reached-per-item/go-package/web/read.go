package web

import (
	"bytes"
	"context"
	"container/heap"
	"encoding/json"
	"errors"
	"fmt"
	"math/rand"
	r2 "math/rand/v2"
	"strings"
	"iter"
	"maps"
	"slices"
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

func order(groups []sort.Interface) {
	for _, group := range groups {
		sort.Sort(group)
		sort.Stable(group)
		sort.IsSorted(group)
	}
}

func queue(groups []heap.Interface) {
	for _, group := range groups {
		heap.Init(group)
	}
}

func collect(groups []iter.Seq[int], entries []iter.Seq2[int, int]) {
	for _, group := range groups {
		slices.Collect(group)
	}
	for _, entry := range entries {
		maps.Collect(entry)
	}
}

func values(ctx context.Context, errs []error, err error) {
	errors.Is(err, ErrMissing)
	context.WithTimeout(ctx, defaultTimeout)
	_ = new(User)
	for _, problem := range errs {
		errors.Is(problem, ErrMissing)
		context.WithTimeout(ctx, defaultTimeout)
		_ = new(User)
	}
}

func callbacks(items []string) {
	for _, item := range items {
		strings.ContainsFunc(item, store.Match)
		bytes.ContainsFunc([]byte(item), store.Match)
		rand.Shuffle(4, store.Swap)
		r2.Shuffle(4, store.Swap)
	}
}

const timeout = 10
var ErrEmpty = store.Empty
type Local struct{}

func localValues(ctx context.Context, err error) {
	errors.Is(err, ErrEmpty)
	context.WithTimeout(ctx, timeout)
	_ = new(Local)
	store.Visit(excluded)
}

func labels(items []int) {
	store.Visit(value)
	for _, value := range items {
		fmt.Sprint(value)
	}
	store.Visit(value)
	value := 7
	fmt.Sprint(value)
}

func parameter(value int) { fmt.Sprint(value) }
func (value Local) method() { fmt.Sprint(value) }

func scopes(item any, jobs chan int) {
	{
		var value int
		fmt.Sprint(value)
	}
	{
		const value = 42
		fmt.Sprint(value)
	}
	switch value := item.(type) {
	case int:
		fmt.Sprint(value)
	}
	select {
	case value := <-jobs:
		fmt.Sprint(value)
	}
	if value := 1; value > 0 {
		fmt.Sprint(value)
	}
	for value := 0; value < 1; value++ {
		fmt.Sprint(value)
	}
	store.Visit(value)
}

func sameFile(labels int) { fmt.Sprint(labels) }

func worker(value func()) {
	store.Visit(value)
}

func workerVar() {
	var value func()
	store.Visit(value)
}

func workerShort() {
	value := func() { store.Query() }
	store.Visit(value)
}

func inferredVar() {
	var value = func() { store.Query() }
	store.Visit(value)
}

func separateBindings() {
	value, callback := 1, func() { store.Query() }
	fmt.Sprint(value)
	callback()
}

func sameFileClosure() {
	_, labels := 1, (func() { store.Query() })
	store.Visit(labels)
}
