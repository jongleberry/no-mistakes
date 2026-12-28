import Fastify from 'fastify'
const app = Fastify()
app.get('/hours', hours)
app.register(import('@fastify/cors'))
