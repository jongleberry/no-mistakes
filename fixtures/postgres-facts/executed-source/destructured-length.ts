import { read } from 'db'

function petals() { return [1, 2] }
function empty() { return [] }
function sparse() {
  const buds = [1]
  buds[5] = 2
  return buds
}
function conditional(bloom) {
  const buds = [1]
  if (bloom) buds.push(2)
  return buds
}
function escaped() {
  const buds = [1]
  rearrange(buds)
  return buds
}

export function garden() {
  const { length } = petals()
  return read(`SELECT id FROM zinnia LIMIT ${length}`)
}
export function tray() {
  const { length: count } = empty()
  return read(`SELECT id FROM lupine LIMIT ${count}`)
}
export function grove() {
  const { length } = sparse()
  return read(`SELECT id FROM sorrel LIMIT ${length}`)
}
export function meadow(bloom) {
  const { length } = conditional(bloom)
  return read(`SELECT id FROM clover LIMIT ${length}`)
}
export function plot() {
  const { length } = escaped()
  return read(`SELECT id FROM fennel LIMIT ${length}`)
}
export function orchard() {
  const { length } = harvest()
  return read(`SELECT id FROM quince LIMIT ${length}`)
}
function thinned() {
  const buds = [1, 2]
  delete buds[0]
  return buds
}
export function border() {
  const { length } = thinned()
  return read(`SELECT id FROM violet LIMIT ${length}`)
}
