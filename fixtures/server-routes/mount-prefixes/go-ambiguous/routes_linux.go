//go:build linux

package app

import "github.com/gin-gonic/gin"

func Attach(group *gin.RouterGroup) {
	group.GET("/app/linux", func(c *gin.Context) {})
}
