import Fastify from 'fastify'
import { users, shared, reports } from './users.mjs'
import { orders } from './barrel.mjs'
const app = Fastify()
app.register(users, { prefix: '/api' })
app.register(shared, { prefix: '/ignored' })
app.register(reports, { prefix: '/v2' })
app.register(orders, { prefix: '/shop' })
export default app
