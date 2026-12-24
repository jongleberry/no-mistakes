const chain = require('./chain');
const direct = require('./direct');
const index = require('./index');
const legacy = require('./legacy');
const member = require('./member');
const renamed = require('./renamed');
const stubbed = require('./stubbed');

const now = new Date();

console.log(chain.formatDate(now), chain.format, direct.format, direct.formatWeek(now));
console.log(index.parse(' a '), legacy.formatDate(now), legacy.formatTime(now), legacy.format);
console.log(member.formatDate(now), member.formatTime(now), stubbed.formatTime(now));
console.log(renamed.formatDate(now), renamed.formatYear(now), renamed.format, renamed.upper('a'));
