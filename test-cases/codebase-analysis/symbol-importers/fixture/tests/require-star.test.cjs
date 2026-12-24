test('require-star', () => {
  const { price } = require('../src/barrel/index');
  expect(price(1)).toBeDefined();
});
