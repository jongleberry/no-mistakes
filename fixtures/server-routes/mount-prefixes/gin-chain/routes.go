package app

import "github.com/gin-gonic/gin"

func h(*gin.Context) {}
func Shop(g *gin.RouterGroup) { g.GET("/bins", h) }
func Leaf(g *gin.RouterGroup) { g.GET("/leaf", h) }
func Deep(g *gin.RouterGroup) { g.GET("/end", h) }
