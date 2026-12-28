export default function plugin(app) {
  app.get('/secret', handler)
}
