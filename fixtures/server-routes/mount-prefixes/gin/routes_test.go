package app

import "github.com/gin-gonic/gin"

func TestMountIgnored(app *gin.Engine) {
	Attach(app.Group("/test-only"))
}
