package app

import "github.com/labstack/echo/v4"

func Pair(a *echo.Group, b *echo.Group) {
	a.GET("/audit", h)
	g := b.Group("/store")
	g.GET("/bins", h)
}

func h(c echo.Context) error { return nil }
