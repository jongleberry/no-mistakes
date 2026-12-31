package sub

import "github.com/labstack/echo/v4"

type Handler struct{}

func Register(g *echo.Group) {
	g.GET("/sub/function", list)
}

func (h *Handler) Register(g *echo.Group) {
	g.GET("/sub/method", list)
}

func list(c echo.Context) error { return nil }
