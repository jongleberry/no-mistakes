async function plugin(app) { app.get('/item', handler) }
module.exports = exports = plugin
exports.autoload = false
