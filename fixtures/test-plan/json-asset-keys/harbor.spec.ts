import { test, expect } from '@playwright/test';
import { harbor } from './src/harbor';

test('harbor', () => expect(harbor).toBe('The harbor'));
