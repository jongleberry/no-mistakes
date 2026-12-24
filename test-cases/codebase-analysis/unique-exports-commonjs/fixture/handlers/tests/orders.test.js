const createOrder = require('../functions/create-order');
const { handler } = require('../functions/list-orders');

test('creates and lists orders', async () => {
  await createOrder.handler({ body: '{}' });
  await handler();
});
