import fp from 'fastify-plugin'
export default fp(async app => {
  app.get('/status', handler)
}, { encapsulate: dynamic })
