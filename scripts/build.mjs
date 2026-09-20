import { build } from 'vite';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readFileSync } from 'node:fs';
import { finalizeDeclarationStyles } from './declaration-styles.mjs';

const root = fileURLToPath(new URL('../', import.meta.url));
const require = createRequire(import.meta.url);

await build({
  configFile: false,
  root,
  build: {
    target: 'es2022',
    outDir: resolve(root, 'dist'),
    emptyOutDir: true,
    lib: {
      entry: {
        'ui/index': resolve(root, 'packages/ui/src/index.ts'),
        'contracts/index': resolve(root, 'packages/contracts/src/index.ts'),
        'runtime-contracts/index': resolve(root, 'packages/runtime-contracts/src/index.ts'),
        'artifact-contracts/index': resolve(root, 'packages/artifact-contracts/src/index.ts'),
        'geometry-contracts/index': resolve(root, 'packages/geometry-contracts/src/index.ts'),
        'viewports/index': resolve(root, 'packages/viewports/src/index.ts'),
        'client/index': resolve(root, 'packages/client/src/index.ts'),
        'host/index': resolve(root, 'packages/host/src/index.ts'),
      },
      formats: ['es'],
      fileName: (_format, entry) => `${entry}.js`,
      cssFileName: 'ui/styles',
    },
    rollupOptions: {
      external: (id) => ['react', 'react-dom', 'react/jsx-runtime', 'react/jsx-dev-runtime', 'lucide-react', 'flatbuffers', 'three'].includes(id) || id.startsWith('three/') || id.startsWith('@jethac/tools-frontend-stack'),
    },
  },
});

const manifestPath = require.resolve('typescript/package.json');
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
const tsc = resolve(dirname(manifestPath), manifest.bin.tsc);
const result = spawnSync(process.execPath, [tsc, '-p', 'tsconfig.build.json'], {
  cwd: root,
  stdio: 'inherit',
});
if (result.error) throw result.error;
if (result.status !== 0) process.exit(result.status ?? 1);
finalizeDeclarationStyles(root);
