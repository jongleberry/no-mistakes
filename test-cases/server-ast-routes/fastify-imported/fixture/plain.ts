export default async function plain(app) {
  app.route({ method: 'GET', url: '/status', handler })
}
