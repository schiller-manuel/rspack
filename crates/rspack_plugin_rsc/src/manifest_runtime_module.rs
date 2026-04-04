use std::sync::Arc;

use indoc::formatdoc;
use rspack_core::{
  RuntimeGlobals, RuntimeModule, RuntimeModuleGenerateContext, RuntimeModuleStage, RuntimeTemplate,
  impl_runtime_module,
};
use rspack_error::{Result, ToStringResultToRspackResultExt};

use crate::{
  plugin_state::PLUGIN_STATES, reference_manifest::RscEntryManifest, utils::to_json_string_literal,
};

#[impl_runtime_module]
#[derive(Debug)]
pub struct RscManifestRuntimeModule {}

impl RscManifestRuntimeModule {
  pub fn new(runtime_template: &RuntimeTemplate) -> Self {
    Self::with_default(runtime_template)
  }
}

#[async_trait::async_trait]
impl RuntimeModule for RscManifestRuntimeModule {
  fn stage(&self) -> RuntimeModuleStage {
    RuntimeModuleStage::Attach
  }

  async fn generate(
    &self,
    context: &RuntimeModuleGenerateContext<'_>,
  ) -> rspack_error::Result<String> {
    let compilation = context.compilation;
    let runtime_template = context.runtime_template;
    let server_compiler_id = compilation.compiler_id();

    let Some(entry_name) = self
      .chunk
      .as_ref()
      .and_then(|chunk_ukey| {
        compilation
          .build_chunk_graph_artifact
          .chunk_by_ukey
          .get(chunk_ukey)
      })
      .and_then(|chunk| {
        chunk.get_entry_options(&compilation.build_chunk_graph_artifact.chunk_group_by_ukey)
      })
      .and_then(|entry_options| entry_options.name.clone().map(Arc::from))
    else {
      return Ok(String::new());
    };

    let plugin_state = PLUGIN_STATES.get(&server_compiler_id).ok_or_else(|| {
      rspack_error::error!(
        "Failed to find RSC plugin state for compiler (ID: {}).",
        server_compiler_id.as_u32()
      )
    })?;

    let entry_state = plugin_state.entries.get(&entry_name).ok_or_else(|| {
      rspack_error::error!(
        "RSC entry state not found for entry {:?} (compiler ID: {}).",
        entry_name,
        server_compiler_id.as_u32()
      )
    })?;
    let server_manifest = &entry_state.server_actions;
    let client_manifest = &entry_state.client_modules;
    let server_consumer_module_map = entry_state.server_consumer_module_map.as_ref();
    let module_loading = plugin_state.module_loading.as_ref().ok_or_else(|| {
      rspack_error::error!(
        "Missing RSC moduleLoading config in plugin state. Ensure ClientPlugin is applied."
      )
    })?;

    let rsc_manifest = RscEntryManifest {
      server_manifest,
      client_manifest,
      server_consumer_module_map,
      module_loading,
      entry_css_files: &entry_state.entry_css_files,
      module_css_files: &entry_state.module_css_files,
      entry_js_files: &entry_state.entry_js_files,
      runtime_entry_name: entry_state
        .runtime_entry_name
        .as_ref()
        .or(plugin_state.runtime_entry_name.as_ref()),
    };

    Ok(formatdoc! {
      r#"
        {require_name}.rscM = JSON.parse({rsc_manifest_json});
        if (!globalThis.__rspack_rsc__) {{
          var __rspack_rsc_require__ = typeof require === "function"
            ? require
            : typeof __rspack_createRequire_require === "function"
              ? __rspack_createRequire_require
              : typeof __non_webpack_require__ === "function"
                ? __non_webpack_require__
                : null;
          var __rspack_rsc_react__ = __rspack_rsc_require__
            ? __rspack_rsc_require__("react")
            : null;
          var __rspack_rsc_on_client_reference__ = null;
          var __rspack_rsc_load_css_for_module__ = function(resource) {{
            var manifest = globalThis.__rspack_rsc__ && globalThis.__rspack_rsc__.manifest;
            var cssHrefs = manifest && manifest.moduleCssFiles
              ? manifest.moduleCssFiles[resource]
              : undefined;

            if (!__rspack_rsc_react__ || !cssHrefs || cssHrefs.length === 0) {{
              return null;
            }}

            return __rspack_rsc_react__.createElement(
              __rspack_rsc_react__.Fragment,
              null,
              ...cssHrefs.map(function(href) {{
                return __rspack_rsc_react__.createElement("link", {{
                  key: "css:" + href,
                  rel: "stylesheet",
                  href: href,
                  type: "text/css",
                  "data-rsc-css-href": href,
                }});
              }})
            );
          }};
          var __rspack_rsc_wrap_css_for_module__ = function(value, name, resource) {{
            if (typeof value !== "function" || !__rspack_rsc_react__) {{
              return value;
            }}

            var wrapper = function(props) {{
              return __rspack_rsc_react__.createElement(
                __rspack_rsc_react__.Fragment,
                null,
                __rspack_rsc_load_css_for_module__(resource),
                __rspack_rsc_react__.createElement(value, props)
              );
            }};

            try {{
              Object.defineProperty(wrapper, "name", {{ value: name }});
            }} catch (_err) {{}}

            return wrapper;
          }};

          var __rspack_rsc_get_client_reference_deps__ = function(clientModuleId) {{
            var manifest = globalThis.__rspack_rsc__ && globalThis.__rspack_rsc__.manifest;
            if (!manifest || !manifest.clientManifest) return undefined;
            var prefix = (manifest.moduleLoading && manifest.moduleLoading.prefix) || "/";
            var normalizedPrefix = prefix.endsWith("/") ? prefix.slice(0, -1) : prefix;
            var js = [];
            var css = [];
            for (var resourcePath in manifest.clientManifest) {{
              var entry = manifest.clientManifest[resourcePath];
              if (entry.id !== clientModuleId) continue;
              for (var i = 1; i < entry.chunks.length; i += 2) {{
                var chunkFile = entry.chunks[i];
                if (typeof chunkFile !== "string") continue;
                var href = /^https?:\/\//.test(chunkFile) ? chunkFile
                  : normalizedPrefix + (chunkFile.charAt(0) === "/" ? chunkFile : "/" + chunkFile);
                if (chunkFile.endsWith(".css")) {{
                  css.push(href);
                }} else {{
                  js.push(href);
                }}
              }}
              var entryCss = manifest.entryCssFiles && manifest.entryCssFiles[resourcePath];
              if (entryCss) {{
                for (var j = 0; j < entryCss.length; j++) {{
                  var cssFile = entryCss[j];
                  var cssHref = /^https?:\/\//.test(cssFile) ? cssFile
                    : normalizedPrefix + (cssFile.charAt(0) === "/" ? cssFile : "/" + cssFile);
                  css.push(cssHref);
                }}
              }}
              return {{ js: js, css: css }};
            }}
            return undefined;
          }};

          globalThis.__rspack_rsc__ = {{
            manifest: {require_name}.rscM,

            setOnClientReference: function(callback) {{
              __rspack_rsc_on_client_reference__ = callback || null;

              // Wrap serverConsumerModuleMap with a Proxy that fires the callback
              // when React's Flight decoder looks up a client module during SSR decode.
              var manifest = globalThis.__rspack_rsc__.manifest;
              if (!manifest || !manifest.serverConsumerModuleMap) return;

              var original = manifest.__rspack_rsc_original_scmm__ || manifest.serverConsumerModuleMap;
              manifest.__rspack_rsc_original_scmm__ = original;

              if (!callback) {{
                manifest.serverConsumerModuleMap = original;
                return;
              }}

              manifest.serverConsumerModuleMap = new Proxy(original, {{
                get: function(target, prop, receiver) {{
                  var value = Reflect.get(target, prop, receiver);
                  if (typeof prop === "string" && value && __rspack_rsc_on_client_reference__) {{
                    var deps = __rspack_rsc_get_client_reference_deps__(prop);
                    if (deps) {{
                      __rspack_rsc_on_client_reference__({{
                        id: prop,
                        deps: deps,
                        runtime: "rsbuild",
                      }});
                    }}
                  }}
                  return value;
                }},
              }});
            }},

            wrapCssForModule: __rspack_rsc_wrap_css_for_module__,
          }};

          globalThis.__rspack_rsc_manifest__ = {require_name}.rscM;
        }}
      "#,
      require_name = runtime_template.render_runtime_globals(&RuntimeGlobals::REQUIRE),
      rsc_manifest_json = to_json_string_literal(&rsc_manifest).to_rspack_result()?,
    })
  }
}
