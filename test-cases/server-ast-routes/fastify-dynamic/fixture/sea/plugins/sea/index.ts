async function plugin(app) {
  app.get('/tides', tides)
}
export default plugin
