import { defineConfig } from '@playwright/test';
import { projects } from '@lists';

export default defineConfig({ projects, use: { baseURL: 'http://localhost:3000' } });
