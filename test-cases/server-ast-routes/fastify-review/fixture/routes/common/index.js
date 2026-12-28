const { fastifyPlugin } = require('fastify-plugin')
module.exports = fastifyPlugin(async app => { app.get('/common', handler) })
