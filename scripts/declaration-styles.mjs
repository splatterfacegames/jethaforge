import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { relative, resolve, sep } from 'node:path';

const declarationCssImports = new Map([
  ['ui/src/Controls.d.ts', ['./controls.css']],
  ['ui/src/Modal.d.ts', ['./dialogs.css']],
  ['ui/src/Toast.d.ts', ['./dialogs.css']],
  ['ui/src/docking/DockWorkspace.d.ts', ['./docking.css']],
  ['ui/src/ContextMenu.d.ts', ['./styles.css', './context-menu.css']],
  ['ui/src/index.d.ts', ['./styles.css']],
]);

const publicStylesDeclaration = 'export {};\n';

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function maskComments(source) {
  const masked = source.split('');
  let mode = 'code';
  let quote;
  for (let index = 0; index < source.length; index += 1) {
    const character = source[index];
    const next = source[index + 1];
    if (mode === 'line-comment') {
      if (character === '\n' || character === '\r') mode = 'code';
      else masked[index] = ' ';
      continue;
    }
    if (mode === 'block-comment') {
      if (character === '*' && next === '/') {
        masked[index] = ' ';
        masked[index + 1] = ' ';
        index += 1;
        mode = 'code';
      } else if (character !== '\n' && character !== '\r') {
        masked[index] = ' ';
      }
      continue;
    }
    if (quote) {
      if (character === '\\') index += 1;
      else if (character === quote) quote = undefined;
      continue;
    }
    if (character === '/' && next === '/') {
      masked[index] = ' ';
      masked[index + 1] = ' ';
      index += 1;
      mode = 'line-comment';
    } else if (character === '/' && next === '*') {
      masked[index] = ' ';
      masked[index + 1] = ' ';
      index += 1;
      mode = 'block-comment';
    } else if (character === '"' || character === "'" || character === '`') {
      quote = character;
    }
  }
  return masked.join('');
}

function isFile(path) {
  try {
    return statSync(path).isFile();
  } catch {
    return false;
  }
}

function isDirectory(path) {
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
}

function safePath(root, relativePath) {
  const rootPath = resolve(root);
  const target = resolve(rootPath, relativePath);
  if (target !== rootPath && !target.startsWith(`${rootPath}${sep}`)) {
    throw new Error(`Unsafe declaration target: ${relativePath}`);
  }
  return target;
}

function declarationFiles(root) {
  if (!isDirectory(root)) throw new Error(`Missing emitted declaration directory: ${root}`);
  const files = [];
  const visit = (directory) => {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const path = resolve(directory, entry.name);
      if (entry.isDirectory()) visit(path);
      else if (entry.isFile() && entry.name.endsWith('.d.ts')) files.push(path);
    }
  };
  visit(root);
  return files;
}

function startsImportStatement(source, lineStart, lineEnd) {
  let cursor = lineStart;
  while (cursor < lineEnd && (source[cursor] === ' ' || source[cursor] === '\t')) cursor += 1;
  if (source.slice(cursor, cursor + 6) !== 'import') return false;
  const next = source[cursor + 6];
  return next === undefined || next === ' ' || next === '\t' || next === '(';
}

function topLevelImportStatements(source) {
  const statements = [];
  let mode = 'code';
  let quote;
  let braceDepth = 0;
  let statement;
  let lineStart = 0;

  while (lineStart <= source.length) {
    const nextLineFeed = source.indexOf('\n', lineStart);
    const rawLineEnd = nextLineFeed === -1 ? source.length : nextLineFeed;
    const lineEnd = rawLineEnd > lineStart && source[rawLineEnd - 1] === '\r' ? rawLineEnd - 1 : rawLineEnd;
    if (statement === undefined && mode === 'code' && quote === undefined && braceDepth === 0 && startsImportStatement(source, lineStart, lineEnd)) {
      statement = { start: lineStart, end: lineEnd, semicolonEnd: undefined };
    }

    for (let index = lineStart; index < rawLineEnd; index += 1) {
      const character = source[index];
      const next = source[index + 1];
      if (mode === 'line-comment') continue;
      if (mode === 'block-comment') {
        if (character === '*' && next === '/') {
          index += 1;
          mode = 'code';
        }
        continue;
      }
      if (quote !== undefined) {
        if (character === '\\') index += 1;
        else if (character === quote) quote = undefined;
        continue;
      }
      if (character === '/' && next === '/') {
        index += 1;
        mode = 'line-comment';
      } else if (character === '/' && next === '*') {
        index += 1;
        mode = 'block-comment';
      } else if (character === '"' || character === "'" || character === '`') {
        quote = character;
      } else if (character === '{') {
        braceDepth += 1;
      } else if (character === '}' && braceDepth > 0) {
        braceDepth -= 1;
      } else if (character === ';' && statement !== undefined) {
        statement.end = lineEnd;
        statement.semicolonEnd = index + 1;
        statements.push(statement);
        statement = undefined;
      }
    }

    if (mode === 'line-comment') mode = 'code';
    if (nextLineFeed === -1) {
      if (statement !== undefined) {
        statement.end = lineEnd;
        statements.push(statement);
      }
      break;
    }
    lineStart = nextLineFeed + 1;
  }
  return statements;
}

function stripKnownImport(relativePath, source, expectedSpecifier) {
  const expectedSpecifiers = expectedSpecifier ?? [];
  const statements = topLevelImportStatements(source);
  const exactMatches = [];
  for (const specifier of expectedSpecifiers) {
    const exact = new RegExp(
      `^[\\t ]*import[\\t ]+(["'])${escapeRegExp(specifier)}\\1[\\t ]*;[\\t ]*$`,
    );
    const matches = statements.filter(statement => exact.test(maskComments(source.slice(statement.start, statement.end))));
    if (matches.length > 1) throw new Error(`Duplicate CSS import in ${relativePath}: ${specifier}`);
    if (matches.length === 1) exactMatches.push({ statement: matches[0], specifier });
  }
  const cssStatements = statements.filter(statement => /\.css/.test(maskComments(source.slice(statement.start, statement.end))));
  for (const statement of cssStatements) {
    if (!exactMatches.some(match => match.statement === statement)) {
      throw new Error(
        `Unexpected CSS import in ${relativePath}; add the expected import to declarationCssImports in scripts/declaration-styles.mjs`,
      );
    }
  }
  if (exactMatches.length === 0) return source;
  let finalized = source;
  for (const { statement } of exactMatches.sort((left, right) => right.statement.start - left.statement.start)) {
    const suffix = finalized.slice(statement.semicolonEnd, statement.end);
    if (suffix.trim() !== '') {
      finalized = `${finalized.slice(0, statement.start)}${finalized.slice(statement.semicolonEnd)}`;
      continue;
    }
    const removeEnd = finalized[statement.end] === '\r' && finalized[statement.end + 1] === '\n'
      ? statement.end + 2
      : finalized[statement.end] === '\n'
        ? statement.end + 1
        : statement.end;
    finalized = `${finalized.slice(0, statement.start)}${finalized.slice(removeEnd)}`;
  }
  return finalized;
}

/**
 * Finalize TypeScript's emitted UI declarations without relying on a TS AST.
 * The generated type files are text output, while the source CSS remains a
 * runtime bundler input and the public stylesheet has one explicit export.
 */
export function finalizeDeclarationStyles(root) {
  const sourceStyles = safePath(root, 'packages/ui/src/styles.css');
  const runtimeStyles = safePath(root, 'dist/ui/styles.css');
  if (!isFile(sourceStyles)) throw new Error(`Missing source stylesheet: ${sourceStyles}`);
  if (!isFile(runtimeStyles)) throw new Error(`Missing built stylesheet: ${runtimeStyles}`);

  const typesRoot = safePath(root, 'dist/types');
  const files = declarationFiles(typesRoot);
  const byRelativePath = new Map(
    files.map(path => [relative(typesRoot, path).split(sep).join('/'), path]),
  );
  for (const relativePath of declarationCssImports.keys()) {
    if (!byRelativePath.has(relativePath)) throw new Error(`Missing emitted declaration: ${relativePath}`);
  }

  const updates = [];
  for (const [relativePath, path] of byRelativePath) {
    const expectedSpecifier = declarationCssImports.get(relativePath);
    const source = readFileSync(path, 'utf8');
    const finalized = stripKnownImport(relativePath, source, expectedSpecifier);
    if (finalized !== source) updates.push([path, finalized]);
  }

  const publicStyles = safePath(root, 'dist/ui/styles.d.ts');
  const existingPublicStyles = isFile(publicStyles) ? readFileSync(publicStyles, 'utf8') : undefined;
  for (const [path, contents] of updates) writeFileSync(path, contents);
  if (existingPublicStyles !== publicStylesDeclaration) writeFileSync(publicStyles, publicStylesDeclaration);
}
