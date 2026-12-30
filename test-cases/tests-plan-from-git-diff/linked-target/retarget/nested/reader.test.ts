import { expect, test } from 'vitest';
const modules = import.meta.glob('./alias/inner/*.ts');
test('loads modules', () => expect(Object.keys(modules)).toHaveLength(1));
