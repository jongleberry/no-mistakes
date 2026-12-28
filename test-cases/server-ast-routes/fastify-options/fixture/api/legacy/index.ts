export default function legacy(app) {
  app.get('/status', status)
}
export const autoConfig = { prefix: '/old' }
