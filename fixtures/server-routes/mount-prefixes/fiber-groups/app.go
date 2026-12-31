package app

import (
	"example.com/fibergroups/admin"
	"example.com/fibergroups/sub"
	"github.com/gofiber/fiber/v2"
)

func Register(app *fiber.App, prefix string) {
	AttachGroup(app.Group("/v1"))
	app.Route("/v2", func(r fiber.Router) {
		AttachRouter(r)
	})
	app.Route("/v3", sub.Attach)
	app.Mount("/admin", admin.NewApp())
	ops := admin.NewApp()
	app.Mount("/ops", ops)
	dyn := app.Group(prefix)
	dyn.Get("/orphan", list)
	app.Route(prefix, func(r fiber.Router) {
		r.Get("/dyn-route", list)
	})
	app.Mount(prefix, admin.NewApp())
}
