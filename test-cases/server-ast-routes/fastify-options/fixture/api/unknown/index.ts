export const autoPrefix = process.env.PREFIX
export default function weather(app) {
  app.get('/forecast', forecast)
}
