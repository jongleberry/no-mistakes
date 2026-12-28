import { api } from './api'
export const read = () => api.get('/status')
