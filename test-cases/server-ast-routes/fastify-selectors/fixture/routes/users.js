module.exports = async app => {
  app.register(async child => {
    child.get('/users', handler)
  }, { prefix: '/v1' })
}
module['exports'].autoPrefix = '/public'
