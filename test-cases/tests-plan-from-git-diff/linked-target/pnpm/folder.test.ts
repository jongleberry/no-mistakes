import { price } from './folder/price';
import { expect, test } from 'vitest';
test('folder', () => expect(price).toBe(1));
