import Fastify from 'fastify'
const cors = require('@fastify/cors')
const app = Fastify()
app.get('/hours', hours)
app.register(cors)
