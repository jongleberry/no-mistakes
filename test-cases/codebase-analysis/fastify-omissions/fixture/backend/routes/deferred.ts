export default async function routes(app) {
  app.register(child => child.get('/status', handler), options)
}
