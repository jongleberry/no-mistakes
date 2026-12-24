exports.up = function (knex) {
  return knex.schema.createTable('posts', (table) => table.increments());
};

exports.down = function (knex) {
  return knex.schema.dropTable('posts');
};

exports.config = { transaction: false };
