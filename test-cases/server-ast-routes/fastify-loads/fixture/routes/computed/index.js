module.exports = async app => { app.get('/computed', handler) }
module.exports['autoPrefix'] = '/public'
