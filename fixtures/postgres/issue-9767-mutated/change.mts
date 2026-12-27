import {lookup} from './data.mts'
export function change(name:string) {
  lookup('r').table = name
}
