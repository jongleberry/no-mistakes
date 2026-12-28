import Fastify from 'fastify'
import fp from 'fastify-plugin'
import { createRequire } from 'node:module'
import { join } from 'node:path'
import standard, { admin as named } from './plugins.mjs'
import * as plugins from './plugins.mjs'
import forwarded, { star, loader } from './barrel.mjs'
import wrapped from './wrapped.mjs'
import built from './built.mjs'
import empty from './empty.mjs'
const require = createRequire(import.meta.url)
const { extra: selected } = require('./common.cjs')
const app = Fastify()
async function local(app) { app.get('/local', async () => 'ok') }
app.register(async function inline(app) { app.get('/inline', async () => 'ok') }, { prefix: '/p0' })
app.register(local, { prefix: '/p1' })
app.register(standard, { prefix: '/p2' })
app.register(named, { prefix: '/p3' })
app.register(plugins.staff, { prefix: '/p4' })
app.register(require('./common.cjs'), { prefix: '/p5' })
app.register(selected, { prefix: '/p6' })
app.register(forwarded, { prefix: '/p7' })
app.register(star, { prefix: '/p8' })
app.register(fp(wrapped), { prefix: '/p9' })
app.register(built, { prefix: '/p10' })
app.register(empty, { prefix: '/p11' })
app.register(loader, { dir: join(import.meta.dirname, 'routes'), options: { prefix: '/load' } })
export default app
