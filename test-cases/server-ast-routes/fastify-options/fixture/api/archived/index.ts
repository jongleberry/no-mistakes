export default function archived(app) {
  app.get('/archives', archive)
}
archived.autoload = false
