import { price } from './file';
import { expect, test } from 'vitest';
test('file', () => expect(price).toBe(1));
