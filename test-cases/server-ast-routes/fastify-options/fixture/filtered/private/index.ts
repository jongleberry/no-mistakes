export default function internal(app) {
  app.get('/internal', internalHandler)
}
