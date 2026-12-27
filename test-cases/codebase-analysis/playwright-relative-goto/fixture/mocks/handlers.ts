import { http, HttpResponse } from 'msw'
export const handler = http.get('/api/photo', () => HttpResponse.json({ id: 42 }))
