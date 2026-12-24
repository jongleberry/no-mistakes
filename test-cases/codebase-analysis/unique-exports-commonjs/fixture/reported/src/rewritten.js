let { assigned, destructured, iterated } = require('./origin');
var { redeclared } = require('./origin');
var redeclared = redeclared || (() => 2);

assigned = () => 2;
({ destructured } = { destructured: () => 2 });
for (iterated of [() => 2]) {
  iterated();
}

module.exports = { assigned, destructured, iterated, redeclared };
