package warehouse

import "github.com/gin-gonic/gin"

type CatalogRoutes struct {
	Parent gin.IRouter
}

func (c CatalogRoutes) Attach(parent gin.IRouter, routes gin.IRoutes) {
	c.Parent.Group("/field").GET("", Show)
	parent.Group("/param").GET("", Show)
	routes.GET("/search", Show)
}

func Show(c *gin.Context) { c.Status(200) }
