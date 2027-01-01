import { send as save, request } from '@example/transport'
export default async function Page() {
  await save('/items/7')
  await request('POST', '/items/8')
  return null
}
