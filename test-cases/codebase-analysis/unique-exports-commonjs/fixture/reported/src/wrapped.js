const { wrapped, member } = require('./origin');

module.exports = {
  wrapped: (...args) => wrapped(...args),
  member: member.bind(null),
};
