/**
 * @rspack/core/rsc/ssr
 *
 * SSR-side RSC runtime API for rspack.
 */

function getRsc() {
  var rsc = globalThis.__rspack_rsc__;
  if (!rsc) {
    throw new Error(
      '@rspack/core/rsc/ssr: globalThis.__rspack_rsc__ is not initialised. ' +
        'Ensure the RSC server plugin is applied and the bundle has been loaded.',
    );
  }
  return rsc;
}

export function getManifest() {
  return globalThis.__rspack_rsc_manifest__ || __webpack_require__.rscM;
}

/**
 * Register a callback that fires every time a client component reference is
 * resolved during SSR Flight stream decode.
 *
 * @param {((ref: { id: string, deps: { js: string[], css: string[] }, runtime: 'rsbuild' }) => void) | null | undefined} callback
 */
export function setOnClientReference(callback) {
  getRsc().setOnClientReference(callback);
}
