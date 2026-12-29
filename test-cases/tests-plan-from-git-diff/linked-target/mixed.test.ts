import { price } from './folder/alias';
import { expect, test } from 'vitest';
test('mixed', () => expect(price).toBe(1));
