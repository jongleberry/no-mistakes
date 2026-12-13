import { Public } from './exported-alias.mjs'
declare function write(): number;
class Restored extends Public {
  read(value = write()) { return value }
}
new Restored().run([1, 2])
