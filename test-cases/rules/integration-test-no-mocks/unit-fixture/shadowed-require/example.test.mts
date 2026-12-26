import { createRequire } from 'node:module'
function lookup(require: (key: string) => string) {
  return require('nock')
}
const mock = require('nock')
function load() {
  const require = createRequire(import.meta.url)
  return require('nock')
}
lookup(key => key)
load()
const factory = { require(key: string) { return key } }
factory.require('nock')
import nock = require('nock')
import util = require('node:util')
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
function localFn() {
  function require(key: string) { return key }
  return require('nock')
}
function localArrow() {
  const require = (key: string) => key
  return require('nock')
}
withLet()
withVar()
withReassigned()
localFn()
localArrow()
export { fromModule, mock, nock, util }
import helper = require('./helper'); function sameLine(require: (key: string) => string) { return require('nock') }
import type erasedNock = require('nock')
sameLine(key => key)
