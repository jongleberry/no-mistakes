import {read} from 'db'
import {build} from './build.mts'
export function report(id?:string){const q=build(id);return read(q.text,q.values)}
