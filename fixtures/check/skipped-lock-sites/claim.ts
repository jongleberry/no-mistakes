import { query } from 'quarry-db';
query('SELECT id FROM slabs FOR UPDATE');
import { openStone } from 'quarry-db';
import type { StoneReader } from 'quarry-db';
