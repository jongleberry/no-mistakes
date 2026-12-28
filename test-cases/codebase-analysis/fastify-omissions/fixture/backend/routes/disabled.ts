export const autoload = false
export default async function routes(app) {
  app.get('/status', handler)
}
