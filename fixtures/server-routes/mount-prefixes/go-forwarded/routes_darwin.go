//go:build darwin

package app

import "github.com/gin-gonic/gin"

func Attach(group *gin.RouterGroup) {
	register(group)
}
