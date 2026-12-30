package app

import "github.com/gin-gonic/gin"

func h(*gin.Context) {}

func MountLocal(app *gin.Engine) {
	AttachBoth(app.Group("/local"))
}

func AttachBoth(g *gin.RouterGroup) {
	g.GET("/shared", h)
}

func AttachMixed(g *gin.RouterGroup) {
	g.GET("/mixed", h)
}
