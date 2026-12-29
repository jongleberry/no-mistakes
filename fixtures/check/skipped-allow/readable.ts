import { query } from 'quarry-db';
query('SELECT id FROM orders FOR UPDATE');
