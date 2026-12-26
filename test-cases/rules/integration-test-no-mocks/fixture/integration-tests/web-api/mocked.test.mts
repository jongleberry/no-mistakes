const server = await import('msw/node')
function lookup(require: (key: string) => string) {
  return require('nock')
}
lookup(key => key)
const factory = { require(key: string) { return key } }
factory.require('nock')
const mock = require('nock')
import nock = require('nock')
import util = require('node:util')
