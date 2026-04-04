/**
 * @rspack/core/rsc/browser
 *
 * Browser-side RSC manifest API for rspack.
 */

export function getManifest() {
  return globalThis.__rspack_rsc_manifest__ || __webpack_require__.rscM;
}
