async function plugin(app) { app.get('/item', handler) }
var x = exports = module.exports = plugin
exports.autoPrefix = '/declared'
