// The TypeScript package's lint: at least as strict as the vue-package variant's (HQ practices/lint-strictness.md).
// Typed presets, plus the size and complexity rules at their defaults for the library code
// (HQ practices/refactoring-and-smells.md, smell-to-rule). Types are checked by tsc, formatting by hand.
import js from "@eslint/js";
import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";

export default defineConfig(
  { ignores: ["node_modules/**"] },
  js.configs.recommended,
  tseslint.configs.strictTypeChecked,
  tseslint.configs.stylisticTypeChecked,
  { languageOptions: { parserOptions: { projectService: true, tsconfigRootDir: import.meta.dirname } } },
  { files: ["*.js"], extends: [tseslint.configs.disableTypeChecked] },
  {
    files: ["src/**/*.ts"],
    rules: {
      complexity: "error",
      "max-params": "error",
      "max-depth": "error",
      "max-lines-per-function": "error",
      "no-console": "error",
    },
  },
);
