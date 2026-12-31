package app

import "github.com/gin-gonic/gin"

func ListGin(c *gin.Context) {}

func AttachGin(parent *gin.RouterGroup) {
	items := parent.Group("/shop")
	items.GET("/bins", ListGin)
}
