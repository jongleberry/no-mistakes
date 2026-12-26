import { remote, shared } from "./member-ids";
const local = { save: "local-save", cancel: "local-cancel", set tag(value: string) { this.save = value; } };
change(shared);
export const page = <>
  <button data-pw={local.save} />
  <button data-pw={local["save"]} />
  <button data-pw={remote.save} />
  <button data-pw={remote["save"]} />
  <button data-pw={shared.save} />
  <button data-pw={shared["save"]} />
</>;
