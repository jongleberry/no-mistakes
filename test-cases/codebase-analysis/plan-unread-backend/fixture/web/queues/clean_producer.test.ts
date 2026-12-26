import { sendPaid } from './clean_producer';

test('sends paid', () => {
  sendPaid({ send: async () => {} });
});
