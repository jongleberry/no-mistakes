package app

import (
	"github.com/gin-gonic/gin"
	"github.com/labstack/echo/v4"
)

func RegisterEcho(app *echo.Echo) {
	AttachEcho(app.Group( /* version */ "/v1"))
}

func RegisterGin(app *gin.Engine) {
	AttachGin(app.Group( /* first */ "/v1"))
	AttachGin(app.Group((/* second */ "/v2")))
}
