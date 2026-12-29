export default [
  { rules: { "no-new-func": "error", "no-extend-native": "error", "prefer-object-spread": "error", "no-eval": "error" } },
  { files: ["src/*.js"], languageOptions: { globals: { Function: "off", Widget: "off" } } },
  { files: ["src/restored.js"], languageOptions: { globals: { Function: "readonly" } } },
  { files: ["src/array.js"], languageOptions: { globals: { Function: true, Array: "off" } } },
];
