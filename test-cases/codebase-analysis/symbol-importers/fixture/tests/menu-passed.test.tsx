import { Menu } from '../src/menu/passed';
import { expect, test } from 'vitest';

test('item', () => {
  expect(<Menu.Item></Menu.Item>).toBeDefined();
});
