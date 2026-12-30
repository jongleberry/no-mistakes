package app

import "github.com/gin-gonic/gin"

func mount(e *gin.Engine, prefix string) {
	Register(e.Group(prefix))
}
