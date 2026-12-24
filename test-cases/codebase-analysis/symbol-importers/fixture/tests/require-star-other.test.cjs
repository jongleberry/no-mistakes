test('require-star-other', () => {
  const { tax } = require('../src/barrel/index');
  expect(tax(1)).toBeDefined();
});
