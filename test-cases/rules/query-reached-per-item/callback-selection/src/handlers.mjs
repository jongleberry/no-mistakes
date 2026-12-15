import { write } from './db.mjs';

async function clean(_id) {}
async function save(id) {
  await write(id);
}

export const handlers = {
  clean,
  save,
};
