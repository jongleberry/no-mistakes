package app

import (
	"github.com/gin-gonic/gin"
	"github.com/labstack/echo/v4"
)

func RegisterUsers(g *gin.RouterGroup) {
	g.GET("", list)
	g.GET("/:id", show)
	g.Group("/recent").GET("", list)
}

func RegisterOrders(g *echo.Group) {
	g.GET("", orders)
	pending := g.Group("/pending")
	pending.GET("", orders)
}

func list(c *gin.Context) {}
func show(c *gin.Context) {}
func orders(c echo.Context) error { return nil }
