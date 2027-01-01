package api

import "github.com/gin-gonic/gin"

func Register(g *gin.RouterGroup) {
	g.GET("/items", list)
}

func list(c *gin.Context) {}
