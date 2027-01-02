import { sendRequest } from './transport.ts'

export function directCall(id: string): string {
  return sendRequest(id)
}
