import fp from 'fastify-plugin'
export const users = fp(async app => {
  app.get('/list', async () => 'list')
}, { encapsulate: true })
export const shared = fp(async function shared(app) {
  app.get('/public', async () => 'public')
})
async function report(app) {
  app.get('/report', async () => 'report')
}
export const reports = fp(report, { encapsulate: true })
