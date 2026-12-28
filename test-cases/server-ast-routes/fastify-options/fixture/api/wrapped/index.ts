import fp from 'fastify-plugin'
const plugin = fp(async app => {
  app.get('/wrapped', wrapped)
}, options)
export default plugin
