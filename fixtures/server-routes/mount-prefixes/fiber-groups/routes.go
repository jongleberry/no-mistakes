package app

import "github.com/gofiber/fiber/v2"

func AttachGroup(g *fiber.Group) {
	g.Get("", list)
	g.Get("/bins", list)
}

func AttachRouter(r fiber.Router) {
	r.Get("", list)
	r.Get("/items", list)
}

func list(c *fiber.Ctx) error { return c.SendStatus(200) }
