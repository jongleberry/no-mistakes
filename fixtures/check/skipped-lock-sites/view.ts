import { read } from 'quarry-db';
read('SELECT DISTINCT id FROM slabs OFFSET 4');
