const mount = '/staff'
export { mount as autoPrefix }
export default function crew(app) {
  app.get('/roster', roster)
}
