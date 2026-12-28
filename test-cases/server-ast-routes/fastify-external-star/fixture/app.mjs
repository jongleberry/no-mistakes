import Fastify from 'fastify'
import { users } from './barrel.mjs'
const app = Fastify()
app.register(users, { prefix: '/api' })
