export const Bun = {
  spawn(_cmd: string[], _opts?: unknown) {},
  spawnSync(_cmd: string[], _opts?: unknown) {},
  $(_strings: TemplateStringsArray) {},
  env: {
    SAFE_DIR: "fixtures",
  },
};
export const command = ["widget-preview", "serve"];
