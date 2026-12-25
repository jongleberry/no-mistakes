import fs from 'node:fs';
import path from 'node:path';
console.log(fs.existsSync(path.join('a', 'b')));
