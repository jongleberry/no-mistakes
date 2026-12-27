function harbor(app) {
  app.get('/boats', boats)
}
harbor.autoPrefix = '/staff'
export { harbor as default }
