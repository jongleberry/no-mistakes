export const autoPrefix = 'v1'
export default function status(app) {
  app.get('/status', checkStatus)
}
