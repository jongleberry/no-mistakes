export const prefixOverride = '/public'
export default function dock(app) {
  app.get('/schedule', schedule)
}
