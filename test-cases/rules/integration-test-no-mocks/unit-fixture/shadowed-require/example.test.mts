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
