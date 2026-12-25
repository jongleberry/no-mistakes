import { sendRefunded } from './latin1_producer';

test('sends refunded', () => {
  sendRefunded({ send: async () => {} });
});
