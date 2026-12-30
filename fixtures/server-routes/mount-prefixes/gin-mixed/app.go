package app

import "github.com/gin-gonic/gin"

func Register(app *gin.Engine, dynPrefix string) {
	AttachBoth(app.Group("/cross"))
	AttachMixed(app.Group("/v1"))
	AttachMixed(app.Group(dynPrefix))
}
