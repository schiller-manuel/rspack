import { renderToReadableStream } from 'react-server-dom-rspack/server';
import { getManifest } from '@rspack/core/rsc/ssr';
import { App } from '../App';

const appResource = new URL('../App.js', import.meta.url).pathname;

export const renderRscStream = () => {
  return renderToReadableStream(<App />);
};

it('should expose entry JS and CSS files for server entries', async () => {
  expect(App.entryJsFiles).toBeDefined();
  expect(App.entryCssFiles).toBeDefined();
  expect(App.moduleCssFiles).toBeDefined();

  expect(App.entryJsFiles.length).toEqual(1);
  expect(App.entryJsFiles[0]).toMatch(/\.js$/);

  expect(App.entryCssFiles.length).toEqual(1);
  expect(App.entryCssFiles[0]).toMatch(/\.css$/);

  expect(App.moduleCssFiles.length).toEqual(1);
  expect(App.moduleCssFiles[0]).toMatch(/\.css$/);
});

it('should initialise globalThis.__rspack_rsc__ namespace', () => {
  const rsc = globalThis.__rspack_rsc__;
  expect(rsc).toBeDefined();
  expect(typeof rsc.setOnClientReference).toBe('function');
  expect(rsc.manifest).toBeDefined();
  expect(rsc.manifest.clientManifest).toBeDefined();
});

it('should expose manifest via @rspack/core/rsc/ssr', () => {
  const manifest = getManifest();
  expect(manifest).toBeDefined();
  expect(manifest).toBe(__webpack_require__.rscM);
  expect(globalThis.__rspack_rsc_manifest__).toBe(manifest);
});

it('should track client references via setOnClientReference', () => {
  const refs = [];
  globalThis.__rspack_rsc__.setOnClientReference((ref) => {
    refs.push(ref);
  });

  // Access a key in the serverConsumerModuleMap to trigger the Proxy
  const manifest = globalThis.__rspack_rsc__.manifest;
  if (manifest.serverConsumerModuleMap) {
    const keys = Object.keys(manifest.serverConsumerModuleMap);
    if (keys.length > 0) {
      // Just accessing the property should fire the callback via the Proxy
      const _entry = manifest.serverConsumerModuleMap[keys[0]];
      expect(refs.length).toBeGreaterThan(0);
      expect(refs[0].id).toBe(keys[0]);
      expect(refs[0].runtime).toBe('rsbuild');
    }
  }

  // Clean up
  globalThis.__rspack_rsc__.setOnClientReference(null);
});
