import Fastify from 'fastify'
import users from './routes/users/index.js'

const app = Fastify()
app.register(users, { prefix: '/users' })
export default app
