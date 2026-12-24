import * as prices from '../src/price';
import { expect, test } from 'vitest';

test('namespace member', () => {
  expect(prices.price(1)).toBeDefined();
});
