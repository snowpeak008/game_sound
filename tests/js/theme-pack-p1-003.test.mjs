import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { readdir, readFile } from "node:fs/promises";
import { extname, relative, resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";
import { transformWithOxc } from "vite";

const root = resolve(import.meta.dirname, "..", "..");
let themeModulePromise;

async function read(relativePath) {
  return readFile(resolve(root, relativePath), "utf8");
}

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

async function loadThemePack() {
  return JSON.parse(await read("apps/desktop/src/theme/dark-neutral.json"));
}

async function loadThemeModule() {
  if (themeModulePromise) {
    return themeModulePromise;
  }
  const source = await read("apps/desktop/src/theme/index.ts");
  const themePack = await loadThemePack();
  const inlined = source.replace(
    'import darkNeutral from "./dark-neutral.json";',
    `const darkNeutral = ${JSON.stringify(themePack)} as const;`,
  );
  assert.notEqual(inlined, source, "test harness must inline the real dark-neutral ThemePack");

  const result = await transformWithOxc(inlined, "apps/desktop/src/theme/index.ts", {
    lang: "ts",
    sourcemap: false,
    target: "ES2023",
  });
  assert.deepEqual(
    (result.errors ?? []).map((error) => error.message),
    [],
  );

  const encoded = Buffer.from(result.code, "utf8").toString("base64");
  themeModulePromise = import(`data:text/javascript;base64,${encoded}`);
  return themeModulePromise;
}

function createThemeRoot() {
  const properties = new Map();
  return {
    properties,
    style: {
      setProperty(name, value) {
        properties.set(name, value);
      },
    },
    dataset: {},
  };
}

async function collectSourceFiles(directory) {
  const entries = await readdir(directory, { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    const fullPath = resolve(directory, entry.name);
    if (entry.isDirectory()) {
      files.push(...await collectSourceFiles(fullPath));
    } else if ([".css", ".ts", ".tsx"].includes(extname(entry.name))) {
      files.push(fullPath);
    }
  }
  return files;
}

test("P1-003 ThemePack schema accepts dark-neutral and rejects missing required tokens", async () => {
  const schema = JSON.parse(await read("schemas/ui/themepack.v1.schema.json"));
  const darkNeutral = await loadThemePack();
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);

  assert.equal(validate(darkNeutral), true, JSON.stringify(validate.errors));

  const missingToken = clone(darkNeutral);
  delete missingToken.tokens["surface.canvas"];
  assert.equal(validate(missingToken), false);

  const futureMajor = clone(darkNeutral);
  futureMajor["schema.version"] = 2;
  assert.equal(validate(futureMajor), false);
});

test("P1-003 default dark-neutral ThemePack applies semantic CSS variables", async () => {
  const theme = await loadThemeModule();
  const darkNeutral = await loadThemePack();
  const rootNode = createThemeRoot();

  const result = theme.applyDefaultTheme(rootNode);

  assert.equal(result.appliedThemeId, "dark-neutral");
  assert.equal(result.fallbackUsed, false);
  assert.equal(rootNode.dataset.theme, "dark-neutral");
  assert.equal(rootNode.dataset.themeMode, "dark");
  assert.equal(rootNode.properties.get("--surface-canvas"), darkNeutral.tokens["surface.canvas"]);
  assert.equal(rootNode.properties.get("--waveform-primary"), darkNeutral.tokens["waveform.primary"]);
});

test("P1-003 invalid custom ThemePack falls back to built-in dark-neutral", async () => {
  const theme = await loadThemeModule();
  const darkNeutral = await loadThemePack();
  const invalid = clone(darkNeutral);
  delete invalid.tokens["surface.canvas"];
  invalid["theme.id"] = "custom-missing-token";
  const rootNode = createThemeRoot();

  const result = theme.applyThemePack(invalid, rootNode);

  assert.equal(result.appliedThemeId, "dark-neutral");
  assert.equal(result.fallbackUsed, true);
  assert.equal(result.errorCode, "THEME_TOKEN_MISSING");
  assert.equal(rootNode.dataset.theme, "dark-neutral");
  assert.equal(rootNode.dataset.themeFallback, "dark-neutral");
  assert.equal(rootNode.properties.get("--surface-canvas"), darkNeutral.tokens["surface.canvas"]);
});

test("P1-003 bad token types and future major versions are rejected with stable codes", async () => {
  const theme = await loadThemeModule();
  const darkNeutral = await loadThemePack();

  const badToken = clone(darkNeutral);
  badToken.tokens["surface.canvas"] = 42;
  assert.throws(
    () => theme.validateThemePack(badToken),
    (error) => error.name === "ThemePackError" && error.code === "THEME_TOKEN_INVALID",
  );

  const futureMajor = clone(darkNeutral);
  futureMajor["schema.version"] = 2;
  assert.throws(
    () => theme.validateThemePack(futureMajor),
    (error) => error.name === "ThemePackError" && error.code === "THEME_SCHEMA_UNSUPPORTED",
  );
});

test("P1-003 unknown optional ThemePack tokens are preserved when valid", async () => {
  const theme = await loadThemeModule();
  const darkNeutral = await loadThemePack();
  const custom = clone(darkNeutral);
  custom["theme.id"] = "custom-theme";
  custom.tokens["accent.experimental"] = "#123456";
  const rootNode = createThemeRoot();

  const result = theme.applyThemePack(custom, rootNode);

  assert.equal(result.appliedThemeId, "custom-theme");
  assert.equal(result.fallbackUsed, false);
  assert.equal(rootNode.properties.get("--accent-experimental"), "#123456");
});

test("P1-003 failed custom pack rollback does not mutate the built-in theme", async () => {
  const theme = await loadThemeModule();
  const darkNeutral = await loadThemePack();
  const before = JSON.stringify(darkNeutral);
  const invalid = clone(darkNeutral);
  invalid.tokens["surface.canvas"] = "not-a-color";

  const firstRoot = createThemeRoot();
  const rollback = theme.applyThemePack(invalid, firstRoot);
  assert.equal(rollback.fallbackUsed, true);
  assert.equal(JSON.stringify(darkNeutral), before);

  const secondRoot = createThemeRoot();
  const defaultResult = theme.applyDefaultTheme(secondRoot);
  assert.equal(defaultResult.fallbackUsed, false);
  assert.equal(secondRoot.dataset.theme, "dark-neutral");
});

test("P1-003 component source stays free of bare color literals", async () => {
  const sourceRoot = resolve(root, "apps/desktop/src");
  const files = await collectSourceFiles(sourceRoot);
  const offenders = [];

  for (const file of files) {
    const content = await readFile(file, "utf8");
    if (/#[0-9a-f]{3,8}\b/iu.test(content)) {
      offenders.push(relative(root, file));
    }
  }

  assert.deepEqual(offenders, []);
});
