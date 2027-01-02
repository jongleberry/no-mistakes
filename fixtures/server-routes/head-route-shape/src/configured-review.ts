import { apiClient } from '@/api-client'
export const checkReview = (id: string) => apiClient.head(`/review/${id}`)
