package app

import (
	"example.com/ginapp/sub"
	"github.com/gin-gonic/gin"
)

func Register(app *gin.Engine) {
	Attach(app.Group("/v1"))
	sub.Attach(app.Group("/v2"))
}
