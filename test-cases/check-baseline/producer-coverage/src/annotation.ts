import { execute } from '@example/db';
declare const statement: string;
execute(statement);
execute('/* named */ SELECT (');
