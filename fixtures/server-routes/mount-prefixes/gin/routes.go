package app

import "github.com/gin-gonic/gin"

func List(c *gin.Context) {}

func Attach(parent *gin.RouterGroup) {
	items := parent.Group("/shop")
	items.GET("/bins", List)
}

func AttachDual(parent *gin.RouterGroup) {
	parent.GET("/dual", List)
}

func AttachComputed(parent *gin.RouterGroup) {
	parent.GET("/computed", List)
}

func AttachNever(parent *gin.RouterGroup) {
	parent.GET("/alone", List)
}
