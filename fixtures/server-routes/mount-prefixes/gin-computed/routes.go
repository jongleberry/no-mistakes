package app

import "github.com/gin-gonic/gin"

func Register(g *gin.RouterGroup) {
	g.GET("/bins", list)
}

func list(c *gin.Context) {}
