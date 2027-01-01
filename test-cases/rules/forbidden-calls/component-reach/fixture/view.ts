import { execute } from 'example-api'
execute('top')
start()
function start() {
  execute('called')
  next()
}
function next() {
  execute('deeper')
}
function unused() {
  execute('unused')
}
