import load from '@fastify/autoload'
export default function start(app) {
  app.get('/health', health)
  app.register(load, { dir: "./defaults", ...options })
  app.register(load, { dir: './plugins' })
}
