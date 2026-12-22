declare const id: string;
declare const captured: string;
declare function helper(input: string): Promise<void>;
declare const page: { getByText(text: string): Promise<void> };
declare function expect(value: unknown): { toContain(expected: string): void };

// Report: issue #8496 examples
const text = 'SELECT id FROM users';
const step = { sql: `DELETE FROM users WHERE id = ${id}` };
const setup = () => 'INSERT INTO users (id) VALUES (1)';
await helper('UPDATE users SET name = 1');
const ping = 'SELECT 1';

// Clean twins for each example above
const plainText = 'List of user ids';
const cleanStep = { label: `Delete user ${id} from workspace` };
const cleanSetup = () => 'Insert a new user record';
await helper('Update your profile');
const plainPing = 'Select a plan';

// Issue #8496 prose & exempt assertion examples
await page.getByText('Select a plan');
await page.getByText('Return home');
const label = 'Update your profile';
expect(captured).toContain('SELECT id FROM users');

export { text, step, setup, ping, plainText, cleanStep, cleanSetup, plainPing, label };
