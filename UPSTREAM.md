# Current rspack RSC upstream needs for TanStack Start

This doc only describes the current upstream changes TanStack Start needs for the rspack/rsbuild RSC path.

## Goal

TanStack Start needs rspack to expose a small public RSC surface comparable to `@vitejs/plugin-rsc`, plus manifest/runtime support for CSS owned by rendered server modules.

At a high level, Start wants the rspack path to look like the Vite path:

- public browser helpers
- public SSR helpers
- public render entrypoint in the RSC environment
- runtime hooks for client-reference dependency discovery during SSR decode
- manifest data for CSS needed by rendered server modules

## How this maps to Vite

Start's Vite integration uses these public modules from `@vitejs/plugin-rsc`:

- `@vitejs/plugin-rsc/rsc`
- `@vitejs/plugin-rsc/browser`
- `@vitejs/plugin-rsc/ssr`

Rspack should provide the equivalent roles:

- `@rspack/core/rsc/browser`
- `@rspack/core/rsc/ssr`
- runtime support installed by the RSC plugins into the server bundle

The main extra need on rspack is manifest-level CSS ownership data for rendered server modules, because Start relies on that to preserve CSS behavior for nested and conditional server subtrees.

## Required upstream surface

### 1. Public browser helper module

Files:

- `packages/rspack/rsc/browser.js`
- `packages/rspack/package.json`

Current API Start needs:

- `getManifest()`

Why:

- Start's browser-side decode path needs a public way to read the RSC manifest
- this mirrors `@vitejs/plugin-rsc/browser`
- Start should import a public helper, not reach into rspack globals directly

## 2. Public SSR helper module

Files:

- `packages/rspack/rsc/ssr.js`
- `packages/rspack/package.json`

Current API Start needs:

- `getManifest()`
- `setOnClientReference()`

Why:

- Start's SSR decode path needs a public manifest accessor
- Start also needs a callback whenever Flight resolves a client reference during SSR decode
- that callback lets Start collect JS modulepreloads and CSS preloads from the decoded client references
- this is the rspack equivalent of the public SSR helper surface Start already uses from `@vitejs/plugin-rsc/ssr`

## 3. Runtime manifest and client-reference hooks

File:

- `crates/rspack_plugin_rsc/src/manifest_runtime_module.rs`

Current runtime responsibilities Start needs:

- install `globalThis.__rspack_rsc_manifest__`
- install `globalThis.__rspack_rsc__`
- expose `setOnClientReference`
- expose `wrapCssForModule`
- serialize manifest data including `moduleCssFiles`
- provide client-reference dependency lookup from `clientManifest`

Why:

- `setOnClientReference()` is what Start uses during SSR decode to collect referenced JS and CSS assets
- `wrapCssForModule()` is what keeps CSS-owning server components emitting stylesheet links when those components render
- the runtime manifest is the shared source of truth for decode and CSS ownership lookups

## 4. Manifest schema for rendered-module CSS ownership

Files:

- `crates/rspack_plugin_rsc/src/reference_manifest.rs`
- `crates/rspack_plugin_rsc/src/plugin_state.rs`
- `crates/rspack_plugin_rsc/src/component_info.rs`

Current manifest fields Start needs:

- `moduleCssFiles`
- `entryCssFiles`
- `entryJsFiles`
- `moduleLoading`
- `runtimeEntryName` when configured

Why:

- Start needs CSS ownership at rendered module granularity, not only entry granularity
- `moduleCssFiles` is the key field for CSS imported by server components that render inside deeper subtrees
- `entryCssFiles` and `entryJsFiles` still matter for entry-level assets and preloads
- `moduleLoading` gives the public path/prefix needed to turn manifest chunk names into hrefs

## 5. Client plugin plumbing that records CSS and client-module ownership

File:

- `crates/rspack_plugin_rsc/src/client_plugin.rs`

Current behavior Start needs:

- record client module manifest entries
- record CSS files emitted for CSS module resources
- map CSS resources back to owning server resources and server entries
- record entry JS files for preload emission

Why:

- Start renders server subtrees that may own their own CSS modules
- rspack needs to preserve the relationship between CSS assets and the server modules that cause them to render
- Start consumes that manifest data during SSR and browser decode to keep CSS correct across direct load, navigation, nested subtrees, and conditional branches

## 6. Server plugin plumbing for layered entry injection and per-entry manifests

File:

- `crates/rspack_plugin_rsc/src/server_plugin.rs`

Current behavior Start needs:

- collect client component imports per server entry
- collect CSS imports per server entry and per server resource
- inject client entries for the client build
- inject SSR modules into the configured SSR entries
- build per-entry manifests and install the manifest runtime module
- expose `clientEntryName`, `runtimeEntryName`, and `injectSsrModulesToEntries` as server-plugin options

Why:

- Start's rsbuild integration has a layered topology: RSC entry, SSR entry, client entry
- these options let Start express that topology through public rspack APIs instead of adapter-specific hacks
- per-entry manifest generation is what makes the runtime manifest accurate for the current entry

## 7. SWC transform support for CSS-owning server components

File:

- `crates/rspack_loader_swc/src/rsc_transforms/server_resources.rs`

Current behavior Start needs:

- detect direct CSS imports in server-layer modules
- wrap exported server components with `globalThis.__rspack_rsc__.wrapCssForModule(...)`

Why:

- Start renders server components that directly import CSS modules
- when those components render, the CSS needs to be emitted as stylesheet links in the RSC output path
- this transform is the bridge between module-level CSS ownership in the manifest and actual rendered stylesheet emission

## 8. JS/TS binding exposure for the server plugin options

Files:

- `crates/rspack_binding_api/src/plugins/rsc.rs`
- `crates/node_binding/napi-binding.d.ts`
- `packages/rspack/src/builtin-plugin/rsc/RscServerPlugin.ts`
- `packages/rspack/src/builtin-plugin/rsc/index.ts`

Current surface Start needs:

- JS-visible server plugin options for:
  - `clientEntryName`
  - `runtimeEntryName`
  - `injectSsrModulesToEntries`

Why:

- Start configures rspack from JS/TS through rsbuild
- these options must be available end-to-end through the binding layer
- the TS surface should make these options discoverable and typed without casts

## What Start consumes from this surface today

On the Start side, the current rspack integration uses:

- `@rspack/core/rsc/browser#getManifest`
- `@rspack/core/rsc/ssr#getManifest`
- `@rspack/core/rsc/ssr#setOnClientReference`

Start then uses:

- client-reference callbacks to collect JS and CSS preloads during SSR decode
- `moduleCssFiles` to resolve CSS for rendered server modules
- `wrapCssForModule` indirectly through the rspack transform/runtime path

This gives Start the same broad public integration shape it already has on Vite, while keeping rspack-specific CSS ownership and entry wiring inside rspack itself.

## Why this is enough

With this surface, Start can support:

- direct SSR loads of RSC routes
- client-side navigation between RSC routes
- nested CSS-owning server subtrees
- conditional server subtrees that switch CSS ownership
- streamed SSR decode with correct JS/CSS preload collection

That is the complete current upstream story for TanStack Start.
