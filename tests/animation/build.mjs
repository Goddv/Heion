import { build } from 'esbuild';
import { mkdir, readFile, writeFile } from 'node:fs/promises';

// Inline the bundle so the very same fixture works from a file URL or a test server.
const { outputFiles } = await build({
  entryPoints: ['tracks.js'],
  bundle: true,
  minify: true,
  write: false,
  target: 'es2022',
});
const html = await readFile('index.html', 'utf8');
const script = outputFiles[0].text.replaceAll(/<\/script/gi, '<\\/script');
await mkdir('dist', { recursive: true });
await writeFile('dist/index.html', html.replace('<!-- tracks -->', () => `<script>${script}</script>`));
