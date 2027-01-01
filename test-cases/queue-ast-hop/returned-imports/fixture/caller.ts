import primary, { default as named, send as deliver } from './source'
import * as actions from './source'
const alias = deliver
export { send as forward } from './source'
export const submit = () => [deliver(), primary(), named(), actions.send(), alias()]
