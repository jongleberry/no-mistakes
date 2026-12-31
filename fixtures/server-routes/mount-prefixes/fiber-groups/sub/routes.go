package sub

import "github.com/gofiber/fiber/v2"

func Attach(r fiber.Router) {
	r.Get("/stock", list)
}

func list(c *fiber.Ctx) error { return c.SendStatus(200) }
