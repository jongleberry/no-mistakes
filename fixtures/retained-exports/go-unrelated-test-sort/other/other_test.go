package other

import (
	"sort"
	"testing"
)

type byName []string

func (b byName) Len() int           { return len(b) }
func (b byName) Less(i, j int) bool { return b[i] < b[j] }
func (b byName) Swap(i, j int)      { b[i], b[j] = b[j], b[i] }

func TestByName(t *testing.T) { sort.Sort(byName{}) }
