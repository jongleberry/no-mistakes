package sub

import "github.com/labstack/echo/v4"

func List(c echo.Context) error { return nil }

func AttachSub(parent *echo.Group) {
	parent.GET("/sub-bins", List)
}
