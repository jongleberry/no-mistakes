require('./direct.cjs').run();
const api = require('./bound.cjs');
api.run();
require('./safe.mjs').run();
