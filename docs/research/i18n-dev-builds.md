# Translated texts in dev and test builds

Dev and test builds read the `.slint` files at run time through Slint's live preview (`crates/oni-ui/build.rs`),
so every `@tr` there is evaluated by `slint-interpreter`, never by generated code. Since 1.19 the interpreter
bundles the catalogues as compiled code does. Read in the sources of 1.19.1:

- **The live preview passes the catalogues on.** The wrapper it generates
  (`i-slint-compiler/generator/rust_live_preview.rs`) hands the interpreter the include paths, the style, the
  domain, the context and the path `with_bundled_translations` was given
  (`Compiler::set_bundled_translations_path`), under the `bundle-translations` feature, which `oni-hack` turns
  on for every command.
- **The interpreter reads them.** Its compiler loads the `.po` files, each `@tr` becomes a reference into them
  (`eval_translation_reference`), and an instance registers their languages before its bindings are installed.
- **`select_bundled_translation` switches them**, as in a compiled interface: `oni_app::language::speak` sets
  it with the Rust side's own words.

So a dev build speaks the language picked in the window's `@tr` texts and in the Rust side's (`tr`, `tr!`, `trn`)
alike, and a French or Spanish look is judged there as on `--profile app` or `--release`. The window checks that
go through the three languages fail where the interface is not translated.
