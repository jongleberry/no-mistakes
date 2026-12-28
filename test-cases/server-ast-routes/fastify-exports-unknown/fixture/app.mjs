import Fastify from 'fastify'
import fp from 'fastify-plugin'
import opaque from './opaque.mjs'
import factory from './factory.mjs'
import { selected } from './multi.mjs'
import explicit from './explicit.mjs'
const app = Fastify()
app.register(async group => {
  group.register(fp(opaque, runtimeOptions), { prefix: '/ignored' })
  group.register(fp(explicit, { encapsulate: true }), { prefix: '/inner' })
}, { prefix: '/outer' })
app.register(factory)
app.register(selected, { prefix: '/selected' })
