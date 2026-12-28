export default function hooks(app) {
  app.get('/health', health)
}
