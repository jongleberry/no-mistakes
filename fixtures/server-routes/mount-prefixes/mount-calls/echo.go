package app

import "github.com/labstack/echo/v4"

func ListEcho(c echo.Context) error { return nil }

func AttachEcho(parent *echo.Group) {
	items := parent.Group("/shop")
	items.GET("/bins", ListEcho)
}
