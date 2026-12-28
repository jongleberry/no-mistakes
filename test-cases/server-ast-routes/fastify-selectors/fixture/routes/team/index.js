module.exports = async app => {
  app.register(async child => {
    child.register(async inner => {
      inner.route({ method: 'GET', url: '/members', handler })
      inner.route(dynamicRoute)
    }, { prefix: '/staff' })
    child.register(async unknown => {
      unknown.get('/private', handler)
    }, options)
  }, { prefix: '/v2' })
}
