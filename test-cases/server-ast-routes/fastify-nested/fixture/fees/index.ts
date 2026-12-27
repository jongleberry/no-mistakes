export default function fees(app) {
  app.get('/prices', prices)
}
export const autoConfig = { enabled: true }
