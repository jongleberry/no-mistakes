export const autoload = false
export default function disabled(app) {
  app.get('/retired', retired)
}
