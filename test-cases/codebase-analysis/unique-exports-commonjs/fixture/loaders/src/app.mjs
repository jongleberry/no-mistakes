import { makeRequire } from './make-require.mjs';

const require = makeRequire(import.meta.url);
const posts = require('./posts');
const users = require('./users');

console.log(posts.slugify('Hello World'), users.slugify('Ada Lovelace'));
