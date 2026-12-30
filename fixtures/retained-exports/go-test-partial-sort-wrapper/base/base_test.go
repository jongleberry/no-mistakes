package base

import (
	"sort"
	"testing"
)

type wrap struct{ Partial }

func (w wrap) Len() int      { return len(w.Partial) }
func (w wrap) Swap(i, j int) { w.Partial[i], w.Partial[j] = w.Partial[j], w.Partial[i] }

func TestSort(t *testing.T) { sort.Sort(wrap{}) }
