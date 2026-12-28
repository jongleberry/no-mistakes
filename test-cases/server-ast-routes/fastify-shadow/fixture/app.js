import Fastify from 'fastify'
import load from '@fastify/autoload'

function add(app) { return app }
const server = Fastify()
async function routes(app) {
  app.get('/outer', async () => 'ok')
  app.register(async function (app) {
    function add(app) { app.get('/helper', async () => 'ok') }
    const load = async app => { app.get('/plugin', async () => 'ok') }
    add(app)
    app.register(load, { prefix: '/local' })
    app.route({ method: 'GET', url: '/object', handler: async () => 'ok' })
    app.register(async app => {
      app.get('/deep', async () => 'ok')
    }, { prefix: '/nested' })
  }, { prefix: '/v1' })
  app.register(async app => {
    app.get('/hidden', async () => 'ok')
    app.route({ method: 'GET', url: '/secret', handler: async () => 'ok' })
  }, { prefix: process.env.MOUNT })
}
server.register(routes)
