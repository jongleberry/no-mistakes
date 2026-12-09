declare const require: (specifier: string) => { ready: () => unknown };
const helper = require('../helper.cjs');

export const ready = helper.ready;
