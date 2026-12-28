const load = require('@fastify/autoload')
const path = require('node:path')
module.exports = function start(app) {
  app.register(load, { dir: path.resolve(__dirname, 'routes'), routeParams: true })
  app.register(require('@fastify/autoload'), { dir: './private', options: config })
}
