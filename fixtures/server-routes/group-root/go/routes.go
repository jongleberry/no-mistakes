package warehouse

import "github.com/gofiber/fiber/v2"

func Register(app *fiber.App) {
	bins := app.Group("/stock").Group("/bins")
	bins.Get("", ListBins)
}

func ListBins(c *fiber.Ctx) error { return c.SendStatus(200) }

func Attach(parent fiber.Router) {
	parent.Group("/unknown").Get("", ListBins)
}

func Catalog(api fiber.Router) {
	api.Route("/items", func(r fiber.Router) {
		r.Get("", ListBins)
		r.Get("/:id", ListBins)
	})
	api.Mount("/public", inventory())
	v1 := api.Group("/v1")
	v1.Route("/items", func(r fiber.Router) {
		r.Get("", ListBins)
		r.Get("/recent", ListBins)
	})
	v1.Mount("/private", inventory())
}

func inventory() *fiber.App {
	app := fiber.New()
	app.Get("/available", ListBins)
	return app
}
