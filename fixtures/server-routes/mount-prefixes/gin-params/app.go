package app

import (
	"example.com/ginapp/sub"
	"github.com/gin-gonic/gin"
)

func Mount(app *gin.Engine, prefix string) {
	Register(app.Group("/admin"), app.Group("/public"))
	Attach(app, app.Group("/v1"))
	local(app.Group("/inside"), app.Group("/outside"))
	sub.Pair(app.Group("/first"), app.Group("/second"))
	Spread(app.Group("/skip"), app.Group("/zero"), app.Group("/one"))
	Mixed(app.Group("/known"), app.Group(prefix))
}

func local(a, b *gin.RouterGroup) {
	a.GET("/a", h)
	b.Group("/derived").GET("/b", h)
	Relay(b, a)
}
