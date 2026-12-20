import { ROOT, THIRD } from './root'

export function configure() {
  ROOT[0].column = 'a_id'
}

export function changeThird() {
  THIRD[0].column = 'a_id'
  return 'a_votes'
}
