export default async function routes(app) {
  app.register(child => child.get(dynamicUrl, handler))
}
