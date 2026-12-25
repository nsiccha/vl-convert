# Maintained Vega-Lite 6.5 compiler: region selections, legend, literal field and facet size repairs

This fork adds Vega-Lite 6.5 as the default compiler. Its vendored 6.5 module
is built from Vega-Lite source commit
`a01ac3d4e12480d7bf79f9cb928b276e81f16de1`: upstream's region (lasso)
selections ([vega/vega-lite#9723](https://github.com/vega/vega-lite/pull/9723))
together with the continuous fill/stroke legend, literal field, conditional
color legend, empty region path and facet cell size repairs. It is a maintained patch, not the
unmodified npm 6.5.0 release. The other version selectors retain their original
compilers.

The patch preserves a continuous gradient when fill and stroke share a paint
mapping, respects disabled and authored guides, and retains categorical symbol
legends. Static SVG, PNG and PDF exports use the same compiler repair as
AlgebraOfVega's browser renderer.

Literal field references preserve backslashes, dots, brackets and quotes.
Regression, loess and flatten defaults write literal output keys, and generated
tooltip and ARIA expressions preserve field names and title text. Nested input
paths and explicit output aliases retain their semantics. In generated
argmax and argmin titles, both field names appear without reference escapes.
For example, the axis and point description use “a.b for max c.d” when the
fields are named “a.b” and “c.d”.

A facet cell with its own discrete scale and a step is as high (or wide) as the
categories on that scale need. Rows that another layer uses, or that a filter
drops, do not count, and the name of the category field may contain dots,
brackets, quotes and backslashes. Marks, selections and legends inside of the
cell can read its size. A cell of a facet inside of another facet is still sized
by all of its rows.

Conditional color rules (`config.scale.invalid` and value conditions on
field-encoded `color`/`fill`/`stroke` channels) do not leak into unrelated
symbol legends (`shape`, `size`, `strokeDash`, `strokeWidth`, `opacity`), while
explicit symbol colors, `symbolBaseFillColor`, unfilled transparent fills,
color legends, fixed and value-fallback colors, and data mark conditions remain
intact.

Region selections (`"select": "region"`) compile to Vega's `lassoAppend`,
`lassoPath` and `intersectLasso` expressions. A static export shows the initial
state, in which nothing is selected. The brush of a region selection starts
with empty path data; upstream's fallback value `[]` is not valid SVG path data
and appeared as `d="[]"` in exported SVG. The other version selectors do not
support region selections.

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

This compiler-only refresh retains the existing dependency graph. After the
build script, the patch was copied to the existing import-map target
`vl-convert-rs/vendor/cdn.jsdelivr.net/npm/vega-lite@6.5.0/#+esm_3b53f.js`,
the same copy performed by the vendoring tool. No other vendored module changed.

The previous full vendor refresh was generated with Deno 2.9.6. Its dependency
resolution updated the shared D3 patch releases: d3-array 3.2.4 to 3.2.5, d3-color 3.1.0 to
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
