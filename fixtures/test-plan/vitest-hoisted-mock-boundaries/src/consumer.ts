import { fetchItem } from './client.ts'

export async function loadItem(id: string): Promise<string> {
  return fetchItem(id)
}
