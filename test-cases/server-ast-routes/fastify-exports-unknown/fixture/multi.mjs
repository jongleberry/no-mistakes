export default async app => { app.get('/hidden', handler) }
export const selected = async server => { server.route({ method: 'GET', url: '/visible', handler }) }
