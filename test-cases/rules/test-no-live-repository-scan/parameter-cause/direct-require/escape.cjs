const disk = require("node:fs")
const alias = disk.readdirSync
const maybe = require("fs")
maybe.readdirSync?.(process.argv[2])
function wrapped(disk) {
  return disk.readdirSync(".")
}
module.exports = flag ? alias : wrapped
