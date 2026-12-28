import autoload from '@fastify/autoload'
export default async function start(app) {
  app.register(autoload, { dir: runtimeDir })
}
