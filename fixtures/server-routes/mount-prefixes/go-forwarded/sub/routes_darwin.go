//go:build darwin

package sub

import "github.com/gin-gonic/gin"

func Attach(groups ...*gin.RouterGroup) {
	relayDarwin(true, groups...)
}

func relayDarwin(retry bool, groups ...*gin.RouterGroup) {
	group := groups[0]
	forward(false, nil, group)
	if retry && group.BasePath() == "/retry" {
		Attach(group.Group("/nested"))
	}
}
