import { client } from '@/barrel'
export const load = (url: string) => client.get(url)
