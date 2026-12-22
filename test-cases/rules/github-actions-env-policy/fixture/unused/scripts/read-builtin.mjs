import fs from 'node:fs';
console.log(process.env.BUILTIN_USED, fs.existsSync('x'));
