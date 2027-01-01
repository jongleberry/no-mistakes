import { client } from '@/barrel'
const other = new Map()
other.get('/items/1')
export function lookup(client: Map<string, string>) {
  return client.get('/items/2')
}
