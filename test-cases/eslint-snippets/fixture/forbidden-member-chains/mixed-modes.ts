declare const other: any;
declare const src: any;

// Ordinary mode (*.panel.open): member read and destructuring assignment both report.
other.panel.open;
let open: unknown;
({ open } = other.panel);
void open;

// Mutation mode (process.env): writes and destructuring write targets report.
process.env.MODE = "test";
({ a: process.env.MODE } = src);

// Clean twin: reading process.env stays allowed under mutation mode.
const current = process.env.MODE;
void current;
