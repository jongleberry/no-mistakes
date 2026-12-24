const assignedLater = require('./assigned-later');
const { captured } = require('./captured');
const { computed } = require('./computed');
const { conditional } = require('./conditional');
const { defaulted, rest } = require('./not-the-value');
const { duplicated, repeated } = require('./repeated');
const { assigned, destructured, iterated, redeclared } = require('./rewritten');
const { spreadOver } = require('./spread-over');
const { wrapped, member } = require('./wrapped');
const origin = require('./origin');

console.log(assignedLater.asserted(), captured(), computed(), conditional(), defaulted(), rest);
console.log(duplicated(), repeated(), assigned(), destructured(), iterated(), redeclared());
console.log(spreadOver(), wrapped(), member(), origin.rest(), origin.repeated());
