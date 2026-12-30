import { price } from './alias/price';
import { expect, test } from 'vitest';
test('static', () => expect(price).toBe(1));
