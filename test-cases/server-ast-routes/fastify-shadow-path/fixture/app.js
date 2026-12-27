import Fastify from 'fastify'
import load from '@fastify/autoload'
import path, { resolve } from 'node:path'

const server = Fastify()
function configure(path) {
  server.register(load, { dir: path.join(import.meta.dirname, 'routes') })
}
function install() {
  const resolve = () => path.join(import.meta.dirname, 'other')
  server.register(load, { dir: resolve(import.meta.dirname, 'routes') })
}
configure({ join: () => path.join(import.meta.dirname, 'other') })
install()
