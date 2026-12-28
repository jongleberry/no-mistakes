const load = require('@fastify/autoload')
const { join } = require('node:path')
module.exports = async function start(app) {
  app.register(load, { dir: join(__dirname, 'hidden'), options: config })
  app.register(load, { dir: join(__dirname, 'routes') })
}
