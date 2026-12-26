import { createRequire } from 'node:module'

function lookup(require: (key: string) => string) {
  return require('nock')
}
const factory = { require(key: string) { return key } }
factory.require('nock')
function localFn() {
  function require(key: string) { return key }
  return require('nock')
}
function localArrow() {
  const require = (key: string) => key
  return require('nock')
}

const fromModule = module.require('nock')
function withLet() {
  let require = createRequire(import.meta.url)
  return require('nock')
}
function withVar() {
  var require = createRequire(import.meta.url)
  return require('nock')
}
function withReassigned() {
  let require = (key: string) => key
  require = createRequire(import.meta.url)
  return require('nock')
}
const wrapped = { require: createRequire(import.meta.url) }
wrapped.require('nock')
const directLoader = createRequire(import.meta.url)
directLoader('nock')

lookup(key => key)
localFn()
localArrow()
withLet()
withVar()
withReassigned()
export { fromModule }
const prefixed = require('nock' + '-helper')
const templatePrefix = require(`nock/${String('helper')}`)
export { prefixed, templatePrefix }
const $require = (key: string) => key
const dollarResult = $require('nock')
export { dollarResult }
class LocalThis {
  require(key: string) {
    return key
  }
  run() {
    return this.require('nock')
  }
}
class LocalStatic {
  static require(key: string) {
    return key
  }
}
const staticRes = LocalStatic.require('nock')
export { LocalThis, staticRes }
