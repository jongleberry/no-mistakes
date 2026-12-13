import { readFileSync } from 'node:fs';

class Document {
  accessor text = readFileSync(process.env.INPUT_PATH!, 'utf8');
}

export function loadDocument() {
  return new Document();
}
