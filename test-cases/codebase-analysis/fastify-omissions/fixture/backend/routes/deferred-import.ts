import plugin from '../imported'
export default async function routes(app) {
  app.register(plugin, { prefix: runtimePrefix })
}
