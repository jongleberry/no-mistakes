import { client as transport } from '@/barrel'
export function useItem(id: string) {
  return transport.get(`/items/${id}`)
}
