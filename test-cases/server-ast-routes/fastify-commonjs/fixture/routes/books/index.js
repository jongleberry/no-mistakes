module.exports = function books(app) {
  app.get('/list', list)
}
module.exports.autoConfig = { prefix: '/library' }
