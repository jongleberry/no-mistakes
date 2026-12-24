// `@app` is an alias that only the bundler knows.
const posts = require('@app/posts');
const users = require('@app/users');
const admin = require('@app/admin/routes');
const { up } = require('@app/icons/arrows');

console.log(posts.slugify('Hello World'), users.slugify('Ada Lovelace'));
admin.register(up);
