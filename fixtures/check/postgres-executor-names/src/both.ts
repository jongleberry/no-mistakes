import { read as other } from '@other/db';
import { read as configured } from '@example/db';
await other('SELECT 1');
await configured('SELECT 2');
