declare const plan: string;
declare const name: string;
declare const count: number;
declare const captured: string;
declare function expect(value: unknown): { toContain(expected: string): void };

// Short prose that stays quiet: from-less SELECT, non-PostgreSQL variants,
// non-setting SHOW/RESET, bare title-case 2-word PG commands, single bare words
const fromlessSelect = [
  'Select a plan',
  'Select plan',
  `Select ${plan}`,
  `Select a ${plan}`,
  'Select all plans',
  'Select distinct plan',
  'Select one, two',
  'Select *',
];
const nonPostgresForms = [
  'Explain plan',
  'Call support',
  'Load data',
  'Show',
  'Use template',
  'Use ' + name,
  'Print receipt',
  'Return home',
  'Open menu',
  'Assert equal',
  'Raise error',
  'Pragma table_info',
];
const quietShortCommands = [
  'Reset password',
  'Show details',
  'Close dialog',
  'Table view',
  'Truncate users',
  'Release notes',
  'Lock account',
  'Listen live',
  'Notify admins',
  'Execute plan',
  'Discard all',
  'Analyze report',
  'Vacuum logs',
];
const singleBareWords = ['end', 'abort', 'begin', 'commit', 'rollback', 'analyze', 'vacuum'];
const proseWithVars = ['Select ' + name, 'Update ' + count + ' items'];

// Real SQL twins that MUST still be reported
const realSelect = 'SELECT 1';
const realTxSemi = 'BEGIN;';
const realTxMulti = 'BEGIN TRANSACTION';
const realTxComment = '-- start tx\nBEGIN';
const realTruncate = 'TRUNCATE users';
const realTruncateSemi = 'truncate users;';
const realTruncateTable = 'truncate table users';
const realClose = 'CLOSE cur';
const realCloseSemi = 'close cur;';
const realTable = 'TABLE users';
const realTableSemi = 'table users;';
const realShowSetting = 'SHOW search_path';
const realShowDot = 'SHOW app.tenant';
const realShowAll = 'SHOW ALL';
const realShowOneWord = 'SHOW timezone';
const realResetOneWord = 'RESET datestyle';
const realResetRole = 'RESET role';
const realShowPort = 'SHOW port';
const realResetDot = 'RESET app.tenant';
const realResetAll = 'RESET ALL';
const realCall = 'CALL refresh_stats()';
const realExplain = 'EXPLAIN SELECT 1';
const realShowSeed = 'SHOW seed';

// Exempt real SQL twin stays quiet inside exempt call
expect(captured).toContain('SHOW search_path');

export {
  fromlessSelect,
  nonPostgresForms,
  quietShortCommands,
  singleBareWords,
  proseWithVars,
  realSelect,
  realTxSemi,
  realTxMulti,
  realTxComment,
  realTruncate,
  realTruncateSemi,
  realTruncateTable,
  realClose,
  realCloseSemi,
  realTable,
  realTableSemi,
  realShowSetting,
  realShowDot,
  realShowAll,
  realShowOneWord,
  realResetOneWord,
  realResetRole,
  realShowPort,
  realResetDot,
  realResetAll,
  realCall,
  realExplain,
  realShowSeed,
};

// Labels made only of words and numbers stay quiet
export const wordLabels = [
  'Select all',
  'Select one or more',
  'Select date and time',
  'Select 3 items',
  'Show all',
  'Reset all',
  'Set status to active',
  'Set theme to dark',
  'Create database backup',
  'Grant access to admin',
  'Start transaction',
];

// Lowercase SQL made only of words is still reported
export const lowercaseSelect = 'select id from users';
export const lowercaseDelete = 'delete from users';
