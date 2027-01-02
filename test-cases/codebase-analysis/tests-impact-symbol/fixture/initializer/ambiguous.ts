import { seed } from './a'
export const s = seed()
export const list: any[] = []
function add() { return typeof add }
function outer() {
  const add = () => list.push(s)
  add()
}
outer()
