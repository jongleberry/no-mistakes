package app

import "github.com/labstack/echo/v4"

func List(c echo.Context) error { return nil }

func Attach(parent *echo.Group) {
	items := parent.Group("/shop")
	items.GET("/bins", List)
}

func AttachDual(parent *echo.Group) {
	parent.GET("/dual", List)
}

func AttachComputed(parent *echo.Group) {
	parent.GET("/computed", List)
}

func AttachNever(parent *echo.Group) {
	parent.GET("/alone", List)
}

func AttachOuter(parent *echo.Group) {
	AttachInner(parent.Group("/nested"))
}
