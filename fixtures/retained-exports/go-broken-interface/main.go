package main

import (
	"example.org/demo/app"
	"example.org/demo/render"
)

func main() { render.Show(app.Wrapper{}) }
