const disk = require("node:fs")
function names(dir) {
  if (!disk.existsSync(dir)) return []
  return disk.readdirSync(dir).map(file => disk.readFileSync(file))
}
module.exports = names(process.argv[2])
