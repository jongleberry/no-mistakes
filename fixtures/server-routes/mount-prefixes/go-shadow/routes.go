package app

import "github.com/labstack/echo/v4"

func List(c echo.Context) error { return nil }

func AttachOuter(parent *echo.Group) {
	parent.GET("/outer", List)
}

func AttachInner(parent *echo.Group) {
	parent.GET("/inner", List)
}
