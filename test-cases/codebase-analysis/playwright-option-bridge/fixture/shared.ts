import { test as base } from '@playwright/test';
import { options } from './options';
import './setup';

export const test = base.extend(options);
