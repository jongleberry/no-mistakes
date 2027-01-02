export const checkExact = (id: string) => fetch(`/exact/${id}`, { method: 'HEAD' })
