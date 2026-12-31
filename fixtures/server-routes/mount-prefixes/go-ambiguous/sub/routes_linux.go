//go:build linux

package sub

import "github.com/gin-gonic/gin"

func Attach(group *gin.RouterGroup) {
	group.GET("/sub/linux", func(c *gin.Context) {})
}
