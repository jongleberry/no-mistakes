const api = {};

Object.assign(api, require('./posts'), require('./users'));

module.exports = api;
