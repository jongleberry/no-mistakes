declare function write(id: number): number
;([1, 2] as const).forEach(id => write(id))
;([1, 2] as const)['forEach'](id => write(id))
const ids = [1, 2] as const
ids.map(id => write(id))
ids['map'](function(id) { return write(id) })
;[1, 2].forEach(id => write(id))
;[1, 2]['forEach'](id => write(id))
;([1, 2] as const)['map']((id, index, items) => write(items[index]))
function visit(items: number[]) {
  items['map'](value => write(value))
}
visit([1, 2])
