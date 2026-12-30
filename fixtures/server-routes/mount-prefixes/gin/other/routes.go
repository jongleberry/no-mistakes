package other

import "github.com/gin-gonic/gin"

func List(c *gin.Context) {}

func Attach(parent *gin.RouterGroup) {
	parent.GET("/other-bins", List)
}
