import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

// @ts-expect-error The implementation is intentionally a Node ESM script.
import { finalizeDeclarationStyles } from '../scripts/declaration-styles.mjs';

const targetFiles = {
  controls: 'dist/types/ui/src/Controls.d.ts',
  modal: 'dist/types/ui/src/Modal.d.ts',
  toast: 'dist/types/ui/src/Toast.d.ts',
  docking: 'dist/types/ui/src/docking/DockWorkspace.d.ts',
  contextMenu: 'dist/types/ui/src/ContextMenu.d.ts',
  index: 'dist/types/ui/src/index.d.ts',
} as const;

const fixtureFiles = new Set<string>();

function createFixture(overrides: Record<string, string> = {}) {
  const root = mkdtempSync(join(tmpdir(), 'public-css-declarations-'));
  fixtureFiles.add(root);
  mkdirSync(join(root, 'packages/ui/src'), { recursive: true });
  mkdirSync(join(root, 'dist/ui'), { recursive: true });
  mkdirSync(join(root, 'dist/types/ui/src/docking'), { recursive: true });
  writeFileSync(join(root, 'packages/ui/src/styles.css'), 'source stylesheet\n');
  writeFileSync(join(root, 'dist/ui/styles.css'), 'built stylesheet\n');
  const files: Record<string, string> = {
    [targetFiles.controls]: [
      'import { type ReactNode } from "react";',
      'import "./controls.css";',
      'import "./runtime.js";',
      '// import "./controls.css";',
      'export interface ControlsExample { note: "import \'./controls.css\';"; }',
      '',
    ].join('\n'),
    [targetFiles.modal]: [
      '/**',
      " * import './dialogs.css';",
      ' */',
      "import './dialogs.css';",
      'export declare const ModalExample: { body: "import \'./dialogs.css\';" };',
      '',
    ].join('\n'),
    [targetFiles.toast]: [
      "import { type ReactNode } from 'react';",
      "import './dialogs.css';",
      'export type ToastExample = { body: string };',
      '',
    ].join('\n'),
    [targetFiles.docking]: [
      'import { type ReactNode } from "react";',
      'import "./docking.css";',
      'declare namespace Nested { import "./docking.css"; }',
      'export interface DockExample { body: string; }',
      '',
    ].join('\n'),
    [targetFiles.contextMenu]: [
      'import "./styles.css";',
      'import "./context-menu.css";',
      'export declare const menuMarker: string;',
      '',
    ].join('\n'),
    [targetFiles.index]: [
      'import "./styles.css";',
      'export { Modal } from "./Modal";',
      '',
    ].join('\n'),
    ...overrides,
  };
  for (const [relative, contents] of Object.entries(files)) {
    const file = join(root, relative);
    mkdirSync(join(file, '..'), { recursive: true });
    writeFileSync(file, contents);
  }
  return root;
}

function declarationSnapshot(root: string) {
  return Object.fromEntries(
    Object.values(targetFiles).map(relative => [relative, readFileSync(join(root, relative), 'utf8')]),
  );
}

afterEach(() => {
  for (const root of fixtureFiles) rmSync(root, { recursive: true, force: true });
  fixtureFiles.clear();
});

describe('declaration CSS finalizer', () => {
  it('removes only known top-level imports, preserves declaration bytes, and is idempotent', () => {
    const root = createFixture();
    const beforeSource = readFileSync(join(root, 'packages/ui/src/styles.css'), 'utf8');
    const beforeRuntime = readFileSync(join(root, 'dist/ui/styles.css'), 'utf8');

    finalizeDeclarationStyles(root);

    expect(readFileSync(join(root, targetFiles.controls), 'utf8')).toBe([
      'import { type ReactNode } from "react";',
      'import "./runtime.js";',
      '// import "./controls.css";',
      'export interface ControlsExample { note: "import \'./controls.css\';"; }',
      '',
    ].join('\n'));
    expect(readFileSync(join(root, targetFiles.modal), 'utf8')).toBe([
      '/**',
      " * import './dialogs.css';",
      ' */',
      'export declare const ModalExample: { body: "import \'./dialogs.css\';" };',
      '',
    ].join('\n'));
    expect(readFileSync(join(root, targetFiles.toast), 'utf8')).toContain("import { type ReactNode } from 'react';");
    expect(readFileSync(join(root, targetFiles.toast), 'utf8')).not.toContain("import './dialogs.css';");
    expect(readFileSync(join(root, targetFiles.docking), 'utf8')).toContain('declare namespace Nested { import "./docking.css"; }');
    expect(readFileSync(join(root, targetFiles.docking), 'utf8')).not.toMatch(/^import "\.\/docking\.css";/m);
    expect(readFileSync(join(root, targetFiles.contextMenu), 'utf8')).toBe('export declare const menuMarker: string;\n');
    expect(readFileSync(join(root, targetFiles.index), 'utf8')).toBe([
      'export { Modal } from "./Modal";',
      '',
    ].join('\n'));
    expect(readFileSync(join(root, 'dist/ui/styles.d.ts'), 'utf8')).toBe('export {};\n');
    expect(readFileSync(join(root, 'packages/ui/src/styles.css'), 'utf8')).toBe(beforeSource);
    expect(readFileSync(join(root, 'dist/ui/styles.css'), 'utf8')).toBe(beforeRuntime);

    const afterFirstPass = Object.fromEntries(
      [...Object.values(targetFiles), 'dist/ui/styles.d.ts'].map(relative => [relative, readFileSync(join(root, relative), 'utf8')]),
    );
    finalizeDeclarationStyles(root);
    for (const [relative, contents] of Object.entries(afterFirstPass)) {
      expect(readFileSync(join(root, relative), 'utf8')).toBe(contents);
    }
  });

  it('removes both ContextMenu imports in reverse order and remains idempotent', () => {
    const root = createFixture({
      [targetFiles.contextMenu]: [
        "import './context-menu.css';",
        'import "./styles.css";',
        'export declare const menuMarker: string;',
        '',
      ].join('\n'),
    });

    finalizeDeclarationStyles(root);
    expect(readFileSync(join(root, targetFiles.contextMenu), 'utf8')).toBe('export declare const menuMarker: string;\n');
    const afterFirstPass = declarationSnapshot(root);
    finalizeDeclarationStyles(root);
    expect(declarationSnapshot(root)).toEqual(afterFirstPass);
  });

  it('does not treat column-zero imports inside multiline declaration bodies as top-level', () => {
    const root = createFixture({
      [targetFiles.controls]: [
        'import "./controls.css"; // retain this comment',
        'export type TemplateExample = `',
        'import "./controls.css";',
        '`;',
        '',
      ].join('\n'),
      [targetFiles.docking]: [
        'import "./docking.css";',
        'declare namespace Nested {',
        'import "./docking.css";',
        '}',
        '',
      ].join('\n'),
    });

    expect(() => finalizeDeclarationStyles(root)).not.toThrow();
    expect(readFileSync(join(root, targetFiles.controls), 'utf8')).toBe([
      ' // retain this comment',
      'export type TemplateExample = `',
      'import "./controls.css";',
      '`;',
      '',
    ].join('\n'));
    expect(readFileSync(join(root, targetFiles.docking), 'utf8')).toBe([
      'declare namespace Nested {',
      'import "./docking.css";',
      '}',
      '',
    ].join('\n'));
  });

  it('fails closed on a multiline unexpected CSS import', () => {
    const root = createFixture({
      'dist/types/ui/src/Unexpected.d.ts': [
        'import {',
        '  stylesheet,',
        '} from "./unexpected.css";',
        '',
      ].join('\n'),
    });

    expect(() => finalizeDeclarationStyles(root)).toThrow(/CSS import/i);
  });

  it('fails closed on an unexpected top-level CSS side effect with actionable allowlist guidance', () => {
    const root = createFixture({
      'dist/types/ui/src/Unexpected.d.ts': 'import "./unexpected.css";\n',
    });
    const before = declarationSnapshot(root);

    expect(() => finalizeDeclarationStyles(root)).toThrow(
      'Unexpected CSS import in ui/src/Unexpected.d.ts; add the expected import to declarationCssImports in scripts/declaration-styles.mjs',
    );
    expect(declarationSnapshot(root)).toEqual(before);
    expect(() => readFileSync(join(root, 'dist/ui/styles.d.ts'), 'utf8')).toThrow();
  });

  it.each([
    ['a non-bare CSS import', { [targetFiles.controls]: 'import { stylesheet } from "./controls.css";\n' }],
    ['a malformed known CSS import', { [targetFiles.controls]: 'import "./controls.css"\n' }],
    ['a duplicate ContextMenu first specifier', {
      [targetFiles.contextMenu]: [
        'import "./styles.css";',
        "import './styles.css';",
        'import "./context-menu.css";',
        'export declare const menuMarker: string;',
        '',
      ].join('\n'),
    }],
    ['a duplicate ContextMenu second specifier', {
      [targetFiles.contextMenu]: [
        'import "./styles.css";',
        'import "./context-menu.css";',
        "import './context-menu.css';",
        'export declare const menuMarker: string;',
        '',
      ].join('\n'),
    }],
    ['an unrecognized third ContextMenu CSS import', {
      [targetFiles.contextMenu]: [
        'import "./styles.css";',
        'import "./context-menu.css";',
        'import "./other.css";',
        'export declare const menuMarker: string;',
        '',
      ].join('\n'),
    }],
  ])('fails closed on %s without changing declarations', (_name, overrides) => {
    const root = createFixture(overrides);
    const before = declarationSnapshot(root);

    expect(() => finalizeDeclarationStyles(root)).toThrow(/CSS import|Duplicate/i);
    expect(declarationSnapshot(root)).toEqual(before);
    expect(() => readFileSync(join(root, 'dist/ui/styles.d.ts'), 'utf8')).toThrow();
  });

  it('requires both source and built public stylesheets', () => {
    const missingSource = createFixture();
    rmSync(join(missingSource, 'packages/ui/src/styles.css'));
    expect(() => finalizeDeclarationStyles(missingSource)).toThrow(/source.*stylesheet/i);

    const missingRuntime = createFixture();
    rmSync(join(missingRuntime, 'dist/ui/styles.css'));
    expect(() => finalizeDeclarationStyles(missingRuntime)).toThrow(/built.*stylesheet/i);
  });
});
