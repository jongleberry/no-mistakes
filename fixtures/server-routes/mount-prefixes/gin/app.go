package app

import "github.com/gin-gonic/gin"

func Register(app *gin.Engine, dynPrefix string) {
	Attach(app.Group("/v1"))
	AttachDual(app.Group("/v1"))
	AttachDual(app.Group("/v2"))
	AttachComputed(app.Group(dynPrefix))
}
