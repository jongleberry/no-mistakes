import fp from 'fastify-plugin'
export const plugin = fp(async app => { app.get('/named', handler) })
