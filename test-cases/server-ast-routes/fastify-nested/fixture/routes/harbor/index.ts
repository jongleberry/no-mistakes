export default function harbor(app) {
  app.get('/boats', boats)
}
harbor.autoPrefix = '/staff'
