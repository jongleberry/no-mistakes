module.exports = function login(app) {
  app.post('/login', loginHandler)
}
