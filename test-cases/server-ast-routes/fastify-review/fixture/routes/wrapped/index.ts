import fp from 'fastify-plugin'
export const plugin = fp(async app => { app.get('/wrapped', handler) })
export default plugin
