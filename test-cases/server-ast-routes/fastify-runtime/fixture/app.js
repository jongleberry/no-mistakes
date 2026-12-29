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
function chooseLoader() { return load }
if (condition) { chooseLoader = otherFactory }
app.register(chooseLoader(), { dir: path.join(import.meta.dirname, 'conditional'), options: { prefix: '/maybe' } })
function bareLoader() { return load }
if (condition) bareLoader = otherFactory
app.register(bareLoader(), { dir: path.join(import.meta.dirname, 'bare') })
