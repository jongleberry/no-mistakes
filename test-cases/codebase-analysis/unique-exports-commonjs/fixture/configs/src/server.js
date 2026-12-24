const config = require('../config');
const { greeting } = require('../locales/en');
const german = require('../locales/de');
const { database } = require('../config/production');

console.log(config.port, config.databaseUrl, greeting, german.greeting, database.host);
