package app_test

import (
	"example.org/demo/mid"
	"sort"
	"testing"
)

func TestSort(t *testing.T) { sort.Sort(mid.NewItems()) }
