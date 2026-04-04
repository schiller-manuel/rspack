use serde::Deserialize;
use swc_core::{
  common::DUMMY_SP,
  ecma::{
    ast::Pass,
    ast::*,
    utils::{ExprFactory, quote_ident},
    visit::{VisitMut, VisitMutWith, noop_visit_mut_type, visit_mut_pass},
  },
};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
  pub is_react_server_layer: bool,
  pub resource_path: String,
}

pub fn server_resources(config: Config) -> impl Pass {
  visit_mut_pass(ServerResources {
    is_react_server_layer: config.is_react_server_layer,
    resource_path: config.resource_path,
    should_instrument: false,
    is_client_entry: false,
  })
}

struct ServerResources {
  is_react_server_layer: bool,
  resource_path: String,
  should_instrument: bool,
  is_client_entry: bool,
}

impl VisitMut for ServerResources {
  noop_visit_mut_type!();

  fn visit_mut_module(&mut self, module: &mut Module) {
    if !self.is_react_server_layer {
      return;
    }

    self.is_client_entry = has_top_level_directive(module, "use client");
    self.should_instrument = !self.is_client_entry && has_direct_css_import(module);

    if !self.should_instrument {
      return;
    }

    let wrapped_export_names = collect_wrapped_export_names(module);

    module.visit_mut_children_with(self);

    if wrapped_export_names.is_empty() {
      return;
    }

    for export_name in wrapped_export_names {
      module
        .body
        .push(ModuleItem::Stmt(create_wrap_assignment_stmt(
          &export_name,
          &self.resource_path,
        )));
    }
  }

  fn visit_mut_export_decl(&mut self, export_decl: &mut ExportDecl) {
    export_decl.visit_mut_children_with(self);

    if !self.should_instrument {
      return;
    }

    if let Decl::Fn(fn_decl) = &export_decl.decl {
      if !is_component_name(fn_decl.ident.sym.as_str()) {
        return;
      }

      let export_name = fn_decl.ident.sym.to_string();
      let function_expr = Expr::Fn(FnExpr {
        ident: Some(fn_decl.ident.clone()),
        function: fn_decl.function.clone(),
      });

      export_decl.decl = Decl::Var(Box::new(VarDecl {
        span: DUMMY_SP,
        kind: VarDeclKind::Const,
        declare: false,
        decls: vec![VarDeclarator {
          span: DUMMY_SP,
          name: Pat::Ident(fn_decl.ident.clone().into()),
          init: Some(Box::new(create_wrap_call_expr(
            function_expr,
            &export_name,
            &self.resource_path,
          ))),
          definite: false,
        }],
        ..Default::default()
      }));

      return;
    }

    let Decl::Var(var_decl) = &mut export_decl.decl else {
      return;
    };

    for declarator in &mut var_decl.decls {
      let Pat::Ident(binding_ident) = &declarator.name else {
        continue;
      };

      if !is_component_name(binding_ident.id.sym.as_str()) {
        continue;
      }

      let Some(init) = declarator.init.take() else {
        continue;
      };

      declarator.init = Some(Box::new(create_wrap_call_expr(
        *init,
        binding_ident.id.sym.as_str(),
        &self.resource_path,
      )));
    }
  }

  fn visit_mut_function(&mut self, function: &mut Function) {
    function.visit_mut_children_with(self);
  }

  fn visit_mut_arrow_expr(&mut self, arrow: &mut ArrowExpr) {
    arrow.visit_mut_children_with(self);
  }
}

fn collect_wrapped_export_names(module: &Module) -> Vec<String> {
  let mut export_names = Vec::new();

  for item in &module.body {
    match item {
      ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(ExportDefaultDecl {
        decl: DefaultDecl::Fn(fn_expr),
        ..
      })) => {
        if let Some(ident) = &fn_expr.ident {
          if is_component_name(ident.sym.as_str()) {
            export_names.push(ident.sym.to_string());
          }
        }
      }
      _ => {}
    }
  }

  export_names
}

fn is_component_name(name: &str) -> bool {
  name
    .chars()
    .next()
    .map(|first| first.is_ascii_uppercase())
    .unwrap_or(false)
}

fn create_wrap_assignment_stmt(export_name: &str, resource_path: &str) -> Stmt {
  let ident = quote_ident!(export_name);

  Stmt::Expr(ExprStmt {
    span: DUMMY_SP,
    expr: Box::new(Expr::Assign(AssignExpr {
      span: DUMMY_SP,
      op: AssignOp::Assign,
      left: AssignTarget::Simple(SimpleAssignTarget::Ident(ident.clone().into())),
      right: Box::new(create_wrap_call_expr(
        Expr::Ident(ident.into()),
        export_name,
        resource_path,
      )),
    })),
  })
}

fn create_wrap_call_expr(value: Expr, export_name: &str, resource_path: &str) -> Expr {
  let wrap = Expr::Member(MemberExpr {
    span: DUMMY_SP,
    obj: Box::new(Expr::Member(MemberExpr {
      span: DUMMY_SP,
      obj: Box::new(Expr::Ident(quote_ident!("globalThis").into())),
      prop: MemberProp::Ident(quote_ident!("__rspack_rsc__")),
    })),
    prop: MemberProp::Ident(quote_ident!("wrapCssForModule")),
  });

  Expr::Call(CallExpr {
    span: DUMMY_SP,
    callee: Callee::Expr(Box::new(wrap)),
    args: vec![
      value.as_arg(),
      Lit::Str(Str {
        span: DUMMY_SP,
        value: export_name.into(),
        raw: None,
      })
      .as_arg(),
      Lit::Str(Str {
        span: DUMMY_SP,
        value: resource_path.into(),
        raw: None,
      })
      .as_arg(),
    ],
    ..Default::default()
  })
}

fn has_top_level_directive(module: &Module, directive: &str) -> bool {
  module.body.iter().any(|item| {
    matches!(
      item,
      ModuleItem::Stmt(Stmt::Expr(ExprStmt {
        expr,
        ..
      })) if matches!(&**expr, Expr::Lit(Lit::Str(Str { value, .. })) if value.as_str() == Some(directive))
    )
  })
}

fn has_direct_css_import(module: &Module) -> bool {
  module.body.iter().any(|item| {
    if let ModuleItem::ModuleDecl(ModuleDecl::Import(import_decl)) = item {
      return is_css_request(import_decl.src.value.as_str());
    }

    false
  })
}

fn is_css_request(specifier: Option<&str>) -> bool {
  let Some(specifier) = specifier else {
    return false;
  };

  let specifier = specifier.split('?').next().unwrap_or(specifier);

  matches!(
    specifier.rsplit('.').next(),
    Some("css" | "less" | "sass" | "scss" | "styl" | "stylus" | "pcss" | "postcss" | "sss")
  )
}
