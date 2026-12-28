import Fastify from 'fastify'
import plain from './plain'
import wrapped from './wrapped'
const app = Fastify()
app.register(plain, { prefix: '/public' })
app.register(group => {
  group.register(wrapped, { prefix: runtimePrefix })
  group.register(import('./child'), { prefix: '/private' })
}, { prefix: '/api' })
