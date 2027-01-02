package app

import (
	"net/http"

	"example.com/chinamedreturn/admin"
	"github.com/gin-gonic/gin"
	"github.com/go-chi/chi/v5"
)

func Register(r chi.Router, build func() chi.Router) {
	r.Mount("/admin", admin.NewRouter())
	mounted, _ := admin.NewRouterWithErr()
	r.Mount("/rbac", mounted)
	r.Mount("/dyn", admin.NewDynamic(build))
	r.Mount("/explicit", explicitRouter())

	s := localRouter()
	s.Get("/extra", list)

	g := localGin()
	g.GET("/gin-ok", ginHandler)
}

func localRouter() (r chi.Router) {
	r = chi.NewRouter()
	return
}

func explicitRouter() chi.Router {
	r := chi.NewRouter()
	r.Get("/plain", list)
	return r
}

func localGin() (e *gin.Engine) {
	e = gin.New()
	return
}

func list(w http.ResponseWriter, r *http.Request) {}
func ginHandler(c *gin.Context)                   {}
