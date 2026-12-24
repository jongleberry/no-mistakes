import all = require('../price');
const rate = require('../price').tax;

export const describe = (print: (module: object) => string) => `${print(all)} at ${rate}`;
