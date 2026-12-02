# Maintained continuous legend repair

This fork adds Vega-Lite 6.5 as the default compiler. Its vendored 6.5 module
includes the continuous fill/stroke legend repair from Vega-Lite source commit
`0878c99f5afba15e10b1a34ae1109273a5acfa0a`. It is a maintained patch, not the
unmodified npm 6.5.0 release. The other version selectors retain their original
compilers.

The patch preserves a continuous gradient when fill and stroke share a paint
mapping, respects disabled and authored guides, and retains categorical symbol
legends. Static SVG, PNG and PDF exports use the same compiler repair as
AlgebraOfVega's browser renderer.

To rebuild, check out that Vega-Lite source commit (or the distribution branch
with the identical source), install its locked dependencies with `npm ci`, then
run from this repository:

```sh
node vl-convert-vendor/build-legend-patch.mjs /path/to/vega-lite
pixi run vendor
pixi run build-cli
```

The build script verifies the compiler sources and build inputs against the
pinned commit. It reuses Vega-Lite's Rollup browser configuration and emits ESM
with only the existing vendored Vega 6.4.0 as an external dependency. The standard
vendoring tool copies this generated module over the downloaded 6.5.0 module.
No JavaScript source is edited after bundling. All static conversions remain
offline; Node and Deno are build dependencies only.

The vendor refresh was generated with Deno 2.9.6. Its dependency resolution also
updates the shared D3 patch releases: d3-array 3.2.4 to 3.2.5, d3-color 3.1.0 to
3.1.1, and d3-geo 3.1.1 to 3.1.2. Vega remains 6.4.0. Downloaded source maps are
omitted because the embedded module loader does not include them.

Unbundled HTML still links the public npm compiler. Use bundled HTML or
AlgebraOfVega's pinned browser asset when this repair is required in a browser.

## CLI archives

The manually dispatched `aov-cli.yml` workflow builds Linux x86-64, macOS ARM64
and Windows x86-64 archives. It requires the exact reviewed commit, checks the
compiler and static exports on each platform, and records the source commit,
compiler commit and binary SHA-256 inside each archive. The optional publication
step runs only in the public `nsiccha/vl-convert` fork after every build passes.

Release tags are `aov-legend-<first 12 source commit digits>`. Each release has
`vl-convert_linux-64.zip`, `vl-convert_osx-arm64.zip`, `vl-convert_win-64.zip` and
`SHA256SUMS`. Extract the selected archive, then put its `bin` directory on
`PATH` or point `AOV_VL_CONVERT` at its executable. Consumers should pin the
release tag and their archive's SHA-256.
