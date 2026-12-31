package app

import (
	"example.com/ginapp/sub"
	"github.com/labstack/echo/v4"
)

func Mount(app *echo.Echo) {
	Register(app.Group("/v1"))
	sub.Register(app.Group("/v2"))
}
