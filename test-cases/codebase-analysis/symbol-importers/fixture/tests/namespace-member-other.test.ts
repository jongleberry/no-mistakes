import * as prices from '../src/price';
import { expect, test } from 'vitest';

test('namespace member-other', () => {
  expect(prices.tax(1)).toBeDefined();
});
