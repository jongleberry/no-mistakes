import { createRequire } from 'node:module'
const loader = createRequire(import.meta.url)
const box = { require(k) { return k } }
const alias = box
alias.require = loader
box.require('nock')
function replace(obj) { obj.require = loader }
const passed = { require(k) { return k } }
replace(passed)
passed.require('nock')
class Box {
  static require(k) { return k }
  static replace() { this.require = loader }
}
Box.replace()
Box.require('nock')
const plain = { require(k) { return k } }
plain.require('nock')
loader('nock')
const direct = { require(k) { return k } }
direct.require = loader
direct.require('nock')
