//go:build darwin

package sub

import "github.com/gin-gonic/gin"

func Attach(group *gin.RouterGroup) {
	relayDarwin(true, group)
}

func relayDarwin(retry bool, group *gin.RouterGroup) {
	register(group)
	if retry && group.BasePath() == "/retry" {
		Attach(group.Group("/nested"))
	}
}
