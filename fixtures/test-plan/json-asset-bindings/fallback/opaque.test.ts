import { expect, test } from 'vitest';
import phrases from './phrases.json';

test('sees the catalog', () => expect(Object.keys(phrases)).toHaveLength(3));
