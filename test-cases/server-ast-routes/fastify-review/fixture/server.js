const { fastifyAutoload } = require('@fastify/autoload')
const { join } = require('node:path')
module.exports = async function start(app) {
  app.register(fastifyAutoload, { dir: join(__dirname, 'more') })
}
