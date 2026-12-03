import { defineConfig } from "vite-plus";

export default defineConfig({
  fmt: {},
  lint: {
    jsPlugins: [{ name: "vite-plus", specifier: "vite-plus/oxlint-plugin" }],
    rules: { "vite-plus/prefer-vite-plus-imports": "error" },
    options: { typeAware: true, typeCheck: true },
  },
  pack: {
    entry: "main.ts",
    platform: "node",
    dts: true,
    format: ["esm", "cjs"],
    sourcemap: true,
    copy: process.env.CI ? undefined : "build/*.node",
  },
  run: {
    tasks: {
      "build_rust:dev": {
        command: "napi build --esm --platform -o build",
      },
      "build_rust:prod": {
        command: "napi build --esm --platform --release -o build",
      },
      build: {
        command: "vp pack",
        dependsOn: ["build_rust:dev"],
      },
      "build:prod": {
        command: "vp pack",
        dependsOn: ["build_rust:prod"],
      },
    },
  },
});
