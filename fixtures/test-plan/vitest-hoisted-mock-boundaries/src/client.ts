import { sendRequest } from './transport.ts'

export async function fetchItem(id: string): Promise<string> {
  return sendRequest(id)
}
