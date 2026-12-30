import { expect, test } from 'vitest';
const modules = import.meta.glob(['./alias/*.ts', '!./alias/input.ts']);
test('excludes input', () => expect(modules).toEqual({}));
