import { request } from '@example/transport'
export function load(method: string) {
  return request(method, '/items/42?view=card')
}
