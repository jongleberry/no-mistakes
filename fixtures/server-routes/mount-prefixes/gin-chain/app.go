package app

import "github.com/gin-gonic/gin"

func Register(app *gin.Engine) {
	outer(app.Group("/one"))
	outer(app.Group("/two"))
	recursive(app.Group("/tree"))
	deep1(app.Group("/deep"))
	var a, b = app.Group("/a"), app.Group("/b")
	a.GET("/first", h)
	b.GET("/second", h)
}

func outer(g *gin.RouterGroup) { inner(g.Group("/outer")) }
func inner(g *gin.RouterGroup) {
	g.GET("/local", h)
	Shop(g.Group("/shop"))
}

func recursive(g *gin.RouterGroup) {
	Leaf(g)
	if more() {
		recursive(g.Group("/next"))
	}
}

func deep1(g *gin.RouterGroup) { deep2(g) }
func deep2(g *gin.RouterGroup) { deep3(g) }
func deep3(g *gin.RouterGroup) { deep4(g) }
func deep4(g *gin.RouterGroup) { deep5(g) }
func deep5(g *gin.RouterGroup) { deep6(g) }
func deep6(g *gin.RouterGroup) { deep7(g) }
func deep7(g *gin.RouterGroup) { deep8(g) }
func deep8(g *gin.RouterGroup) { Deep(g.Group("/suffix")) }
