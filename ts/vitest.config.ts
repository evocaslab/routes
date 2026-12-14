import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    // A test slower than this is marked with its time in the run output (HQ continuous-improvement).
    slowTestThreshold: 300,
    include: ["tests/**/*.test.ts"],
  },
});
