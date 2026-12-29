import { price } from './external';
import { expect, test } from 'vitest';
test('external', () => expect(price).toBe(1));
