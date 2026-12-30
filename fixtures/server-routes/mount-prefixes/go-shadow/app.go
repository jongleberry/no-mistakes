package app

import "github.com/labstack/echo/v4"

func Register(app *echo.Echo, flag bool) {
	g := app.Group("/v1")
	if flag {
		g := app.Group("/v2")
		AttachInner(g)
	}
	AttachOuter(g)
}
