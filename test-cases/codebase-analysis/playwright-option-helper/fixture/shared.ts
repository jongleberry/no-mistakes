import { test as base } from '@playwright/test';
import { options } from './options';
import './call';

export const test = base.extend(options);
