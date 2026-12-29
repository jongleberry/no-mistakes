import { price } from './chain';
import { expect, test } from 'vitest';
test('chain', () => expect(price).toBe(1));
