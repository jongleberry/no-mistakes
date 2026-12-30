package app

import (
	"github.com/gin-gonic/gin"
	"github.com/labstack/echo/v4"
)

func mount(g *gin.Engine, e *echo.Echo) {
	RegisterUsers(g.Group("/users"))
	RegisterOrders(e.Group("/orders"))
}
