package app

import (
	"example.com/echoapp/sub"
	"github.com/labstack/echo/v4"
)

func Register(app *echo.Echo, dynPrefix string) {
	Attach(app.Group("/v1"))
	AttachDual(app.Group("/v1"))
	AttachDual(app.Group("/v2"))
	AttachComputed(app.Group(dynPrefix))
	AttachOuter(app.Group("/v1"))
	sub.AttachSub(app.Group("/v1"))
}
