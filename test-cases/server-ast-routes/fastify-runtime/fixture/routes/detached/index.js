async function plugin(app) { app.get('/current', handler) }
exports.autoPrefix = '/old'
module.exports = plugin
