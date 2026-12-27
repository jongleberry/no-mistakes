import Fastify from 'fastify'
import load from '@fastify/autoload'
import { join } from 'node:path'
const app = Fastify()
app.register(load, { dir: join(__dirname, 'flat'), dirNameRoutePrefix: false })
app.register(load, { dir: join(__dirname, 'api'), options: { prefix: '/v1' }, routeParams: true })
app.register(load, { dir: join(__dirname, 'custom'), dirNameRoutePrefix: (_, name) => name.toUpperCase() })
app.register(load, { dir: join(__dirname, 'hooks'), autoHooks: true })
app.register(load, { dir: join(__dirname, 'filtered'), ignoreFilter: /private/ })
app.register(load, { dir: join(__dirname, 'shared'), encapsulate: false })
app.register(load, { dir: join(__dirname, 'versions'), options: { prefix: '/api-' } })
