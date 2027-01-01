package app_test

import (
	"example.org/demo/app"
	"example.org/demo/render"
	"testing"
)

func TestShow(t *testing.T) { render.Show(app.Wrapper{}) }

type testContract interface{ TestOnly() }

var _ testContract = app.Wrapper{}
