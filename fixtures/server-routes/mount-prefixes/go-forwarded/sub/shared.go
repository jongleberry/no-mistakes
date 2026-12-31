package sub

import "github.com/gin-gonic/gin"

func register(debug bool, groups ...*gin.RouterGroup) {
	groups[1].GET("/sub/items", func(c *gin.Context) {})
}
