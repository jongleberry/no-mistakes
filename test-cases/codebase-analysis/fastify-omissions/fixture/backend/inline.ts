import Fastify from 'fastify'
const app = Fastify()
app.register(child => child.get('/status', handler), { prefix: runtimePrefix })
