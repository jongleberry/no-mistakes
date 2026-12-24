import { read } from "@example/db";

const trim = (value: string) => value.trim();

export const logger = {
  info: (value: string) => trim(value),
  warn: (value: string) => trim(value),
};

export const stores = {
  item: (id: string) => read(id),
  list: (id: string) => read(id),
};

const formats = {
  upper(value: string) {
    return value.toUpperCase();
  },
};
export default formats;

export const patched = {
  item: (value: string) => trim(value),
};
patched.item = (value) => value;
