package widget

import "testing"

type localConstraint[S ~[]constraintElement, constraintElement any] struct{}

func localFunction[S ~[]constraintElement, constraintElement any]() {}

func TestConstraint(t *testing.T) {
	localFunction[[]int, int]()
}
