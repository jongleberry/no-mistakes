package app

import (
	"example.com/ginapp/sub"
	"github.com/gin-gonic/gin"
)

func h(*gin.Context) {}

func Register(admin, public *gin.RouterGroup) {
	admin.GET("/audit", h)
	public.GET("/bins", h)
	items := public.Group("/shop")
	items.GET("/stock", h)
	left, right := admin.Group("/derived"), public.Group("/derived")
	left.GET("/a", h)
	right.GET("/b", h)
}

func Attach(meta any, g *gin.RouterGroup) {
	g.GET("/version", h)
}

func Relay(left, right *gin.RouterGroup) {
	sub.Pair(right.Group("/right"), left.Group("/left"))
}

func Spread(meta any, groups ...*gin.RouterGroup) {
	groups[1].GET("/last", h)
	groups[0].GET("/initial", h)
	groups[choose()].GET("/unknown", h)
	sub.Forward(groups...)
}

func Mixed(a, b *gin.RouterGroup) {
	a.GET("/ok", h)
	b.GET("/raw", h)
}
