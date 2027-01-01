package other

import (
	"sort"
	"testing"
)

func makeSortable() sort.Interface { return nil }

func TestUnknown(t *testing.T) { sort.Sort(makeSortable()) }
