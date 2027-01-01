package app

import "github.com/labstack/echo/v4"

func AttachInner(parent *echo.Group) {
	parent.GET("/leaf", List)
}
