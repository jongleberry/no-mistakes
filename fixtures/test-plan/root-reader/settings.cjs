const fs = require('node:fs')
function parseSettings(input) {
  return fs.readFileSync(input, 'utf8')
}
parseSettings('assets/count.tf')
parseSettings(process.argv[2])
