import Fastify from 'fastify'
import fp from 'fastify-plugin'
import cors from '@fastify/cors'
const app = Fastify()
app.get('/hours', hours)
app.register(fp(cors))
