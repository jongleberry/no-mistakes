import Fastify from 'fastify'
const app = Fastify()
app.register(child => {
  child.register(inner => inner.get('/status', handler), options)
})
