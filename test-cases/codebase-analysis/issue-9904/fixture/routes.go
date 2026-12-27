package app
import "github.com/gin-gonic/gin"

func hello(c *gin.Context) {}

func Register(router *gin.Engine) { router.GET("/param", hello) }
func Local()                     { r := gin.New(); r.GET("/local", hello) }
func Iface(router gin.IRouter)   { router.GET("/iface", hello) }
func Cl(router *gin.Engine) {
	router.GET("/closure", func(c *gin.Context) { c.Status(200) })
}

func Routes(router gin.IRoutes) { router.GET("/routes", hello) }
