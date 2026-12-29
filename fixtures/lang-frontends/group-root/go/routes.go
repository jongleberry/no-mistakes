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
