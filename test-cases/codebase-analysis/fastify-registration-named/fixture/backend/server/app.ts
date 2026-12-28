import Fastify from 'fastify'
import { fastifyCors as cors } from '@fastify/cors'
const app = Fastify()
app.get('/hours', hours)
app.register(cors)
