import lantern = require("./lantern.js")
import type shade = require("./shade")
import missing = require("./missing")
import light = lantern.light

export const glow: shade.Color = light(missing.color)
