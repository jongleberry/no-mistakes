module.exports = {
  async up(queryInterface) {
    await queryInterface.createTable('tags', {});
  },
  async down(queryInterface) {
    await queryInterface.dropTable('tags');
  },
};
