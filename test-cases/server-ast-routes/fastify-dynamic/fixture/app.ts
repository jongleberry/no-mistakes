import load from '@fastify/autoload'
export default function start(app) {
  app.get('/health', health)
  app.register(load, { dir: process.env.ROUTE_DIR })
}
