export default function hidden(app) {
  app.get('/secret', secret)
}
