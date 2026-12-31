package sub

import "github.com/gin-gonic/gin"

func register(group *gin.RouterGroup) {
	group.GET("/sub/items", func(c *gin.Context) {})
}
