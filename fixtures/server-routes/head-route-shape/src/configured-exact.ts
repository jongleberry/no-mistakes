import { apiClient } from '@/api-client'
export const checkExact = (id: string) => apiClient.head(`/exact/${id}`)
