import Fastify from 'fastify'
import autoload from '@fastify/autoload'
import { join } from 'node:path'
import plugin from './plugin'
const app = Fastify()
app.register(autoload, { dir: join(__dirname, 'routes') })
app.register(plugin, { prefix: runtimePrefix })
