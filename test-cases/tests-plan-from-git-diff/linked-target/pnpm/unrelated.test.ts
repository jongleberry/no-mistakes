import { price } from './unrelated';
import { expect, test } from 'vitest';
test('unrelated', () => expect(price).toBe(1));
