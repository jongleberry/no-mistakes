const assign = require('./barrels/assign');
const { viaAssignedLocal } = require('./barrels/assigned-local');
const { viaFilledLocal } = require('./barrels/filled-local');
const cycle = require('./barrels/cycle');
const { viaBinding } = require('./barrels/binding');
const { viaReplaced } = require('./barrels/replaced');
const { viaSpread } = require('./barrels/spread');
const users = require('./barrels/users');
const wrapped = require('./barrels/wrapped');

console.log(viaSpread('a'), assign.viaAssign('a'), viaBinding('a'), users.viaBinding('a'));
console.log(viaReplaced('a'), wrapped.viaWrapped('a'), wrapped.group.viaGroup('a'));
console.log(viaAssignedLocal('a'), viaFilledLocal('a'));
console.log(cycle.neverDefined);
