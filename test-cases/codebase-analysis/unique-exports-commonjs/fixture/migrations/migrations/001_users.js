async function up(knex) {
  await knex.schema.createTable('users', (table) => table.increments());
}

async function down(knex) {
  await knex.schema.dropTable('users');
}

module.exports = { up, down };
