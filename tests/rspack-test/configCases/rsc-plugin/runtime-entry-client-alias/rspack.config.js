const path = require('node:path');
const { rspack, experiments } = require('@rspack/core');

const { createPlugins, Layers } = experiments.rsc;
const { ServerPlugin, ClientPlugin } = createPlugins();

const ssrEntry = path.join(__dirname, 'src/framework/entry.ssr.js');
const rscEntry = path.join(__dirname, 'src/framework/entry.rsc.js');

const swcLoaderRule = {
  test: /\.jsx?$/,
  use: [
    {
      loader: 'builtin:swc-loader',
      options: {
        jsc: {
          parser: {
            syntax: 'ecmascript',
            jsx: true,
          },
          transform: {
            react: {
              runtime: 'automatic',
            },
          },
        },
        rspackExperiments: {
          reactServerComponents: true,
        },
      },
    },
  ],
};

module.exports = [
  {
    mode: 'production',
    target: 'node',
    entry: {
      ssr: {
        import: ssrEntry,
        layer: Layers.ssr,
      },
      runtime: {
        import: rscEntry,
        layer: Layers.rsc,
      },
    },
    resolve: {
      extensions: ['...', '.jsx'],
    },
    module: {
      rules: [
        swcLoaderRule,
        {
          issuerLayer: Layers.rsc,
          resolve: {
            conditionNames: ['react-server', '...'],
          },
        },
      ],
    },
    plugins: [
      new ServerPlugin({
        clientEntryName: 'main',
        runtimeEntryName: 'runtime',
        injectSsrModulesToEntries: ['ssr'],
        onManifest(manifest) {
          const ssrEntryManifest = manifest.ssr;
          expect(ssrEntryManifest).toBeDefined();
          expect(ssrEntryManifest.runtimeEntryName).toBe('runtime');
          const clientPath = path.join(__dirname, 'src/Client.js');
          const clientManifestExport =
            ssrEntryManifest.clientManifest[clientPath];
          expect(clientManifestExport).toBeDefined();
          expect(
            ssrEntryManifest.serverConsumerModuleMap[clientManifestExport.id],
          ).toEqual({
            '*': expect.objectContaining({
              name: '*',
            }),
          });
        },
      }),
      new rspack.DefinePlugin({
        CLIENT_PATH: JSON.stringify(path.resolve(__dirname, 'src/Client.js')),
      }),
    ],
    output: {
      filename: '[name].js',
    },
    optimization: {
      moduleIds: 'named',
      chunkIds: 'named',
    },
  },
  {
    mode: 'production',
    target: 'web',
    entry: {
      main: {
        import: './src/framework/entry.client.js',
      },
    },
    resolve: {
      extensions: ['...', '.jsx'],
    },
    module: {
      rules: [swcLoaderRule],
    },
    plugins: [new ClientPlugin()],
    output: {
      filename: '[name].js',
    },
    optimization: {
      moduleIds: 'named',
      chunkIds: 'named',
    },
  },
];
