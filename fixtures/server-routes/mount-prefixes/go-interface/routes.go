package app

import (
	"net/http"

	"github.com/labstack/echo/v4"
)

type Registrar interface {
	Attach(*echo.Group)
}

type Impl struct{}

func List(c echo.Context) error { return nil }

func (Impl) Attach(g *echo.Group) {
	g.GET("/bins", List)
}

func Setup(app *echo.Echo, reg Registrar, attachFn func(*echo.Group)) {
	reg.Attach(app.Group("/v1"))
	attachFn(app.Group("/v2"))
	http.ListenAndServe(":8080", app)
}
