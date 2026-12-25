import { read } from "@example/db";

const trim = (value: string) => value.trim();

export const stores = {
  item: (id: string) => read(id),
  label: (id: string) => trim(id),
};

export const logger = {
  info: (value: string) => trim(value),
  warn: (value: string) => trim(value),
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
patched.item = (value) => read(value);
