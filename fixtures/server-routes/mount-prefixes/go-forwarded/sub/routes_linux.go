//go:build linux

package sub

import "github.com/gin-gonic/gin"

func Attach(group *gin.RouterGroup) {
	relayLinux(true, group)
}

func relayLinux(retry bool, group *gin.RouterGroup) {
	register(group)
	if retry && group.BasePath() == "/retry" {
		Attach(group.Group("/nested"))
	}
}
