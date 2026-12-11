import { test, expect } from '@playwright/test';
import { forest } from './src/forest';

test('forest', () => expect(forest).toBe('The forest'));
