declare function Runner(props: { query?: string; label?: string; children?: string }): unknown;
declare function helper(input: string): string;
declare function expect(value: unknown): { toBeTruthy(): void };

// Reported: both quoted and expression-container JSX attributes
const quotedAttr = <Runner query="SELECT id FROM users" />;
const exprAttr = <Runner query={'SELECT id FROM users'} />;

// Quiet: prose attribute and JSX text children (treated as prose)
const proseAttr = <Runner label="Return home" />;
const jsxTextChild = <Runner>SELECT id FROM users</Runner>;

// Exempt: JSX attributes inside an exempt call stay quiet; nested non-exempt call reports
expect(<Runner query="SELECT id FROM users" />).toBeTruthy();
expect(<Runner query={'SELECT id FROM users'} />).toBeTruthy();
expect(<Runner query={helper('SELECT 1')} />).toBeTruthy();

export { quotedAttr, exprAttr, proseAttr, jsxTextChild };
