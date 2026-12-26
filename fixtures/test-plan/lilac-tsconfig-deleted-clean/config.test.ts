import {expect,test} from 'vitest'
class Box {
  set value(v: number) { throw new Error('setter invoked') }
}
class Item extends Box {
  value = 3
}
test('initialization',()=>expect(new Item().value).toBe(3))
