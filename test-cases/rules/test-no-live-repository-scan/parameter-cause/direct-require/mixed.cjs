const disk = require("node:fs")
const names = disk.readdirSync(".")
const other = disk.readdirSync
module.exports = flag ? names : other(process.argv[2])
