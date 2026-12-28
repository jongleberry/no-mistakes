import Fastify from 'fastify'
import load from '@fastify/autoload'
import path from 'node:path'
const app = Fastify()
app.register(async scoped => {
  scoped.register(load, { dir: path.join(import.meta.dirname, 'routes'), appendAutoPrefix: true })
}, { prefix: '/v1' })
app.register(async scoped => {
  scoped.register(load, { dir: path.join(import.meta.dirname, 'hidden') })
}, { prefix: process.env.BASE })
