package other

import "github.com/labstack/echo/v4"

func List(c echo.Context) error { return nil }

func Attach(parent *echo.Group) {
	parent.GET("/other-bins", List)
}
