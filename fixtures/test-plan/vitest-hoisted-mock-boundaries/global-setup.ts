import { fetchItem } from './src/client.ts'

export async function setup() {
  await fetchItem('warmup')
}
