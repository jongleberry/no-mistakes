async function plugin(app) { app.get('/item', handler) }
module.exports = plugin
exports = module.exports
exports.autoPrefix = '/later'
