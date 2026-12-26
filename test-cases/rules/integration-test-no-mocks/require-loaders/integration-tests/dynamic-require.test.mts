const part = String(globalThis.mockPart ?? 'sub')
const dir = './fixtures'
const factory = { require(key: string) { return key } }

const tplForbidden = require(`nock/${part}`)
const concatForbidden = require('nock' + part)
const concatSubpath = require('nock/' + part)
const concatExact = require('nock' + '/lib')

const cleanConcat = require('nock' + '-helper')
const cleanPrefixConcat = require('nock-' + part)
const cleanPrefixTpl = require(`nock-${part}`)
const cleanRelative = require('./' + part)
const cleanConstDir = require(`${dir}/${part}`)
const cleanNonLoader = factory.require(`nock/${part}`)

export {
  tplForbidden,
  concatForbidden,
  concatSubpath,
  concatExact,
  cleanConcat,
  cleanPrefixConcat,
  cleanPrefixTpl,
  cleanRelative,
  cleanConstDir,
  cleanNonLoader,
}
