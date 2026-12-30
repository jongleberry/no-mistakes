package app

import "github.com/labstack/echo/v4"

func Mount(app *echo.Echo) {
	Pair(app.Group("/private"), app.Group("/open"))
	local(app.Group("/one"), app.Group("/two"))
	Pair(opaque(), opaque())
}

func local(groups ...*echo.Group) {
	groups[1].GET("/local", h)
	forward(groups...)
}

func forward(groups ...*echo.Group) {
	groups[0].GET("/forwarded", h)
}
