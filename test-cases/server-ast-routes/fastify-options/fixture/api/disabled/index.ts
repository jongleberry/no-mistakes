const autoload = false
export { autoload }
export default function disabled(app) {
  app.get('/retired', retired)
}
