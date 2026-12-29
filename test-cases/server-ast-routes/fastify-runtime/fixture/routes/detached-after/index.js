async function plugin(app) { app.get('/item', handler) }
module.exports = plugin
exports.autoload = false
