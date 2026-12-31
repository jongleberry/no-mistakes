package sub

import "github.com/gin-gonic/gin"

func forward(debug bool, groups ...*gin.RouterGroup) {
	pass(groups...)
}

func pass(groups ...*gin.RouterGroup) {
	register(false, groups...)
}
