var { captured } = require('./origin');

function replace(next) {
  captured = next;
}

module.exports = { captured, replace };
