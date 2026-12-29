async function plugin(app) { app.get('/item', handler) }
exports = module.exports = plugin
if (condition) { exports = {} }
exports.autoload = false
