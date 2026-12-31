package app

import "github.com/labstack/echo/v4"

type Handler struct{}

func Register(g *echo.Group) {
	g.GET("/app/function", list)
}

func (h *Handler) Register(g *echo.Group) {
	g.GET("/app/method", list)
}

func list(c echo.Context) error { return nil }
