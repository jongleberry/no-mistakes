const posts = require('./posts');
const users = require('./users');

module.exports = Object.freeze({ ...posts, ...users });
module.exports.group = { ...posts, ...users };
