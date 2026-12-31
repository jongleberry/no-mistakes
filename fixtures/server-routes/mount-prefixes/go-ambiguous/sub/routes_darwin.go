//go:build darwin

package sub

import "github.com/gin-gonic/gin"

func Attach(group *gin.RouterGroup) {
	group.GET("/sub/darwin", func(c *gin.Context) {})
}
