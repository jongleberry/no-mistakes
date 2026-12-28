import Fastify from 'fastify'
import load from '@fastify/autoload'
import indirect from './loader.js'
import path from 'node:path'
const app = Fastify()
app.register(load, { dir: path.join(import.meta.dirname, 'routes') })
app.register(indirect, { dir: path.join(import.meta.dirname, 'indirect'), options: { prefix: '/via' } })
app.register(makeLoader(), { dir: path.join(import.meta.dirname, 'factory'), options: { prefix: '/made' } })
function makeLoader() { return load }
app.register(load, { dir: path.join(import.meta.dirname, 'routes-extra'), scriptPattern: /tsx$/ })
