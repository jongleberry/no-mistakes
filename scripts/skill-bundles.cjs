// Regenerates or checks the embedded skill copies; see packages/no-mistakes/scripts/skill-bundles.js.
//
//   node scripts/skill-bundles.cjs          # report copies that differ from their source skill
//   node scripts/skill-bundles.cjs --write  # regenerate every copy
process.exitCode = require("../packages/no-mistakes/scripts/skill-bundles.js").main(
  process.argv.slice(2),
);
