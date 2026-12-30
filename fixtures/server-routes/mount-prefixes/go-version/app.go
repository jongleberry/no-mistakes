package app

import (
	"example.com/project/api/v2"
	"github.com/gin-gonic/gin"
)

func mount(e *gin.Engine) {
	api.Register(e.Group("/v1"))
}
