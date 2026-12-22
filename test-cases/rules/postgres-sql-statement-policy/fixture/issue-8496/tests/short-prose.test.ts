declare const plan: string;
declare const name: string;
declare const count: number;
declare const captured: string;
declare function expect(value: unknown): { toContain(expected: string): void };

// Short prose that sqlparser parses but PostgreSQL rejects or that is a single bare word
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
const nonPostgresForms = ['Explain plan', 'Call support', 'Load data', 'Show'];
const singleBareWords = ['end', 'abort', 'begin', 'commit', 'rollback', 'analyze', 'vacuum'];
const proseWithVars = ['Select ' + name, 'Update ' + count + ' items'];

// Real SQL twins that MUST still be reported
const realSelect = 'SELECT 1';
const realTxSemi = 'BEGIN;';
const realTxMulti = 'BEGIN TRANSACTION';
const realTxComment = '-- start tx\nBEGIN';
const realTruncate = 'TRUNCATE users';
const realCall = 'CALL refresh_stats()';
const realExplain = 'EXPLAIN SELECT 1';

// Valid two-word PostgreSQL command: reported outside exempt calls, quiet inside exempt calls
const resetCmd = 'Reset password';
expect(captured).toContain('Reset password');

export {
  fromlessSelect,
  nonPostgresForms,
  singleBareWords,
  proseWithVars,
  realSelect,
  realTxSemi,
  realTxMulti,
  realTxComment,
  realTruncate,
  realCall,
  realExplain,
  resetCmd,
};
