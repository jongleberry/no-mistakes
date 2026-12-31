package sub

import "github.com/gin-gonic/gin"

func Attach(group *gin.RouterGroup) {
	group.GET("/sub/windows", func(c *gin.Context) {})
}
