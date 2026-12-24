import lib, { named } from './lib.js';
import * as namespace from './lib.js';

export { reexported } from './lib.js';

const later = await import('./lib.js');

console.log(named(), lib.viaDefault(), namespace.viaNamespace(), namespace.default.viaInterop());
console.log((await import('./lib.js')).awaited(), later.awaitedLater());

import('./lib.js').then(({ thenDestructured }) => thenDestructured());
import('./lib.js').then(function (module) {
  return module.thenMember();
});
