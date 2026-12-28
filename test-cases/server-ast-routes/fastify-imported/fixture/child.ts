import fp from 'fastify-plugin'
export default fp(async app => {
  app.get('/orders', handler)
}, { encapsulate: true })
