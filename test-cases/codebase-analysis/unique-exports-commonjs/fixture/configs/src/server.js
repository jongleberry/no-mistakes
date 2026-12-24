const config = require('../config');
const byBranch = require('../config/by-branch');
const { greeting } = require('../locales/en');
const german = require('../locales/de');
const { database } = require('../config/production');

console.log(byBranch.databaseUrl, config.port, config.databaseUrl, greeting, german.greeting, database.host);
