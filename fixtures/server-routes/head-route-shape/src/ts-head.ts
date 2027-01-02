export const checkReview = (id: string) => fetch(`/review/${id}`, { method: 'HEAD' })
