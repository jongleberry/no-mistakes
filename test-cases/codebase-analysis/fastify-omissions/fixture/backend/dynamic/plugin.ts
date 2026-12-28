export default async function routes(app) {
  app.route({ method: 'GET', url: '/status', handler })
}
