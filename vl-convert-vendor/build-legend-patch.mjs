import {execFileSync} from 'node:child_process';
import {copyFile, mkdir} from 'node:fs/promises';
import {resolve, dirname} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';

// Reuse Vega-Lite's browser build, emitting ESM for vl-convert's module loader.
// Its sole external dependency is the Vega already embedded by vl-convert.
const source = 'a01ac3d4e12480d7bf79f9cb928b276e81f16de1';
const checkout = resolve(process.argv[2] ?? '../vega-lite');
execFileSync('git', ['diff', '--exit-code', source, '--', 'src', 'rollup.config.js',
  'package.json', 'package-lock.json', 'tsconfig.build.json'], {cwd: checkout, stdio: 'inherit'});
const destination = fileURLToPath(new URL(
  './patched/cdn.jsdelivr.net/npm/vega-lite@6.5.0/+esm.js', import.meta.url));
await mkdir(dirname(destination), {recursive: true});
process.chdir(checkout);
const {rollup} = await import(pathToFileURL(resolve(checkout, 'node_modules/rollup/dist/es/rollup.js')));
const {default: configs} = await import(pathToFileURL(resolve(checkout, 'rollup.config.js')));
const {output, ...config} = configs[1];
const bundle = await rollup(config);
// TypeScript's declarations are emitted under build/ by the upstream config.
// Keep the Rollup output there too, then copy its pristine bytes to the patch.
const generated = resolve(checkout, 'build/vega-lite.esm.min.js');
try {
  await bundle.write({
    ...output,
    file: generated,
    format: 'esm',
    sourcemap: false,
    paths: {vega: '/npm/vega@6.4.0/+esm'},
    banner: `/*! Vega-Lite 6.5.0, BSD-3-Clause. Region selections (#9723) with continuous legend, literal field (including flatten and aggregate titles), conditional color legend, empty region path and facet cell size repairs, source: ${source}. */`,
  });
  await copyFile(generated, destination);
} finally {
  await bundle.close();
}
