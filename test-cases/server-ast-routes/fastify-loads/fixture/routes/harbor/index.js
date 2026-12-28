const boats = require('./boats')
module.exports = async function (app) {
  app.register(boats)
  app.register(require('./ships'))
  app.register(import('./ferries'))
}
