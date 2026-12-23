exports.config = { transaction: false };

exports.up = (knex) => knex.raw('create index concurrently posts_id on posts (id)');
exports.down = (knex) => knex.raw('drop index posts_id');
