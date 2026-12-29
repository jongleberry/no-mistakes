async function plugin(app) { app.get('/item', handler) }
exports = module.exports = plugin
exports.autoPrefix = '/again'
