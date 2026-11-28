use falcon_cam::{CompileError, CompilerConfig, SvgCompiler};

#[test]
fn scaffold_compiler_exposes_config() {
    let compiler = SvgCompiler::new(CompilerConfig::default());
    assert!(compiler.validate_config().is_ok());
}

#[test]
fn compile_document_reports_not_implemented_for_now() {
    let compiler = SvgCompiler::default();
    let error = compiler.compile_document().unwrap_err();

    assert!(matches!(error, CompileError::FeatureNotImplemented(_)));
}

