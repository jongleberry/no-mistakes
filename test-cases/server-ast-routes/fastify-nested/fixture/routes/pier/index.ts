import settings from './settings'
settings.autoPrefix = '/internal'
export default function pier(app) {
  app.get('/fees', fees)
}
