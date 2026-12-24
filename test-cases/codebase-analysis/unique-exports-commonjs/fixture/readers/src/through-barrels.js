const barrels = require('./barrels');
const { nested } = require('./barrels');
const star = require('./barrels/star');

console.log(star.viaStar(), barrels.nested.viaNested(), nested.viaNestedBinding());
console.log(barrels.helpers.viaHelper(), barrels.publicName());
