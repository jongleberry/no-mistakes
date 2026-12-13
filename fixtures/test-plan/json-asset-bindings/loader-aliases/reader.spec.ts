import { expect, test } from 'playwright/test';
import { banner } from './reader';

test('shows both labels', () => expect(banner()).toEqual(['Glaze', 'Old banner']));
