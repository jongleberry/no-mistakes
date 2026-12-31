package app

import "github.com/gin-gonic/gin"

func Attach(group *gin.RouterGroup) {
	group.GET("/app/windows", func(c *gin.Context) {})
}
