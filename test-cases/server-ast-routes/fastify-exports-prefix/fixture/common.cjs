module.exports = async function common(app) { app.get('/common', async () => 'ok') }
module.exports.extra = async function extra(app) { app.get('/extra', async () => 'ok') }
