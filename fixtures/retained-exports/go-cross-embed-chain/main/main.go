package main

import (
	"example.org/promotedchain/app"
	"example.org/promotedchain/render"
)

func main() {
	render.Format(app.NewDoc())
	render.Show(app.Default, app.Docs.First)
}
