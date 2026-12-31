package app

import "github.com/gin-gonic/gin"

func register(group *gin.RouterGroup) {
	group.GET("/app/items", func(c *gin.Context) {})
}
