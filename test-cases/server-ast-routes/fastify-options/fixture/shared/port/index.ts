export default function port(app) {
  app.get('/departures', departures)
}
