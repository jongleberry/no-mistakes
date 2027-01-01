import { expect, test } from 'vitest';
const mods = import.meta.glob(['./alias/*.ts', '!./alias/skip.ts'], { eager: true });
test('glob', () => expect(Object.keys(mods).length).toBeGreaterThan(0));
