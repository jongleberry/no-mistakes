export default async function routes(app) {
  app.register(child => child.route(dynamicRoute))
}
