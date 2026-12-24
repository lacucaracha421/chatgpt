/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { configDefaults } from "vitest/config";

// Tests for the code in src/ that the tablet client shares. The tablet bundle has its own config
// (vite.mobile.config.ts), and so do its tests (vitest.mobile.config.ts, npm run mobile:test).
export default defineConfig({
  plugins: [react()],
  test: {
    exclude: [...configDefaults.exclude, "**/.tmp/**", "mobile-client/**", "scripts/**/*.test.mjs"], // node --test suites for the perf kit
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    // Timeouts only bound a genuine hang on a loaded host, they never wait on a pass (HOME-OPT-001).
    testTimeout: 20_000,
    hookTimeout: 20_000,
    // Half the cores, so a test run does not stall the browser and other apps (user, 2026-11-05).
    maxWorkers: "50%",
    css: { include: [/src\/styles\/tokens\.css$/] },
  },
});
