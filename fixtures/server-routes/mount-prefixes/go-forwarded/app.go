package app

import (
	"example.com/ginapp/sub"
	"github.com/gin-gonic/gin"
)

func Register(app *gin.Engine) {
	Attach(app.Group("/v1"))
	sub.Attach(app.Group("/v2"))
	Wrap(app.Group("/v1"))
}

func Wrap(groups ...*gin.RouterGroup) {
	Attach(groups[0])
	sub.Attach(groups...)
}
