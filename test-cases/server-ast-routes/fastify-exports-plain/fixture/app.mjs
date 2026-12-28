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
app.register(async function inline(app) { app.get('/inline', async () => 'ok') })
app.register(local)
app.register(standard)
app.register(named)
app.register(plugins.staff)
app.register(require('./common.cjs'))
app.register(selected)
app.register(forwarded)
app.register(star)
app.register(fp(wrapped))
app.register(built)
app.register(empty)
app.register(loader, { dir: join(import.meta.dirname, 'routes') })
export default app
