export const autoPrefix = '/staff'
export default function crew(app) {
  app.get('/roster', roster)
}
