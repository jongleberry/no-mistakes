import { Library } from './public.mjs'
declare function write(): number
class Remote extends Library.Cached { read() { return write() } }
new Remote().run([1, 2])
