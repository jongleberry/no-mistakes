import Fastify from 'fastify'
import plugin from './missing'
const app = Fastify()
app.get('/hours', hours)
app.register(plugin)
