package admin

import "github.com/gofiber/fiber/v2"

func NewApp() *fiber.App {
	a := fiber.New()
	a.Get("/users", list)
	return a
}

func list(c *fiber.Ctx) error { return c.SendStatus(200) }
