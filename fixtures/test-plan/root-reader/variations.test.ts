import { readFileSync } from 'node:fs'
import { expect, test } from 'vitest'

export const published = (file: string) => readFileSync(file, 'utf8')
const second = (_tag: string, file: string) => readFileSync(file, 'utf8')
const load = (file: string) => readFileSync(file, 'utf8')
const path = 'assets/constant.tf'
const forward = (file: string) => load(file)

function redirected(file: string) {
  file = path
  return readFileSync(file, 'utf8')
}
function substitute(readFileSync: (s: string) => string, file: string) {
  return readFileSync(file)
}
function unused() {
  return readFileSync('assets/ignored.tf', 'utf8')
}

test('reader paths', () => {
  expect(published('assets/published.tf')).toContain('published')
  expect(second('assets/ignored.tf', 'assets/second.tf')).toContain('second')
  expect(load(path)).toContain('constant')
  expect(forward('assets/forwarded.tf')).toContain('forwarded')
  expect(redirected('assets/ignored.tf')).toContain('constant')
  expect(substitute(s => s, 'assets/ignored.tf')).toBe('assets/ignored.tf')
})

function unusedCaller() {
  return load('assets/ignored.tf')
}
