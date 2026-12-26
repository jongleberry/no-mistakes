import { bound } from 'reef';
export { relayed } from 'reef';
export const exposed = bound;
export const deferred = import('reef').then(({ late }) => late);
const { sync } = require('reef');
console.log(sync);
