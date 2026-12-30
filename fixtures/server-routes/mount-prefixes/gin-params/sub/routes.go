package sub

import "github.com/gin-gonic/gin"

func Pair(a, b *gin.RouterGroup) {
	a.GET("/x", h)
	b.GET("/y", h)
}

func h(*gin.Context) {}

func Forward(groups ...*gin.RouterGroup) {
	groups[1].GET("/forwarded", h)
}
