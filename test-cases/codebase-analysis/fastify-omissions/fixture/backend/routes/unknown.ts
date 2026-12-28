import fp from 'fastify-plugin'
export default fp(async app => {
  app.register(child => child.get('/status', handler), options)
}, { encapsulate: dynamic })
