package main

import "github.com/gin-gonic/gin"

func h(*gin.Context) {}

func ifAssign(cond bool) {
	app := gin.New()
	g := app.Group("/if-old")
	if cond {
		g = app.Group("/if-new")
	}
	g.GET("/eq", h)
}

func ifShadow(cond bool) {
	app := gin.New()
	g := app.Group("/if-outer")
	if cond {
		g := app.Group("/if-inner")
		g.GET("/inner", h)
	}
	g.GET("/outer", h)
}

func forAssign(items []int) {
	app := gin.New()
	g := app.Group("/for-old")
	for range items {
		g = app.Group("/for-new")
	}
	g.GET("/eq", h)
}

func forShadow(items []int) {
	app := gin.New()
	g := app.Group("/for-outer")
	for range items {
		g := app.Group("/for-inner")
		g.GET("/inner", h)
	}
	g.GET("/outer", h)
}

func switchAssign(k int) {
	app := gin.New()
	g := app.Group("/sw-old")
	switch k {
	case 1:
		g = app.Group("/sw-new")
	default:
	}
	g.GET("/eq", h)
}

func switchShadow(k int) {
	app := gin.New()
	g := app.Group("/sw-outer")
	switch k {
	case 1:
		g := app.Group("/sw-inner")
		g.GET("/inner", h)
	}
	g.GET("/outer", h)
}

func bareBlockAssign() {
	app := gin.New()
	g := app.Group("/blk-old")
	{
		g = app.Group("/blk-new")
	}
	g.GET("/eq", h)
}

func bareBlockShadow() {
	app := gin.New()
	g := app.Group("/blk-outer")
	{
		g := app.Group("/blk-inner")
		g.GET("/inner", h)
	}
	g.GET("/outer", h)
}

func varDeclAssignedInBlock(cond bool) {
	app := gin.New()
	var api *gin.RouterGroup
	if cond {
		api = app.Group("/var-assigned")
	}
	api.GET("/items", h)
}

func blockLocalVar() {
	app := gin.New()
	g := app.Group("/var-outer")
	{
		var g *gin.RouterGroup
		g = app.Group("/var-inner")
		g.GET("/inner", h)
	}
	g.GET("/outer", h)
}
