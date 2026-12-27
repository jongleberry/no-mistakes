import { fixture } from './approved-test';

fixture.setTimeout(60000);
const saved = fixture.slow;
saved();

test('injected', async ({}, info) => {
  info.setTimeout(60000);
  const pace = info.slow;
  pace();
});
