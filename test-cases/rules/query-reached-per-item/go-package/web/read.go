package web

import (
	"bytes"
	"context"
	"container/heap"
	"encoding/json"
	"errors"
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
