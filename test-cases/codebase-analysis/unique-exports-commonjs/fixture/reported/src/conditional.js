const { conditional } = require('./origin');

exports.conditional = conditional;
if (process.env.FAKE) {
  exports.conditional = () => 2;
}
