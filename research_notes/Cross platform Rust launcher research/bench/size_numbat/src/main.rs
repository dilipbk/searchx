use numbat::module_importer::BuiltinModuleImporter;
use numbat::resolver::CodeSource;
use numbat::{Context, InterpreterResult};

fn main() {
    let input = std::env::args().nth(1).unwrap_or_else(|| "1 + 1".to_string());
    let mut ctx = Context::new(BuiltinModuleImporter::default());
    let _ = ctx.interpret("use prelude", CodeSource::Internal).expect("prelude");
    match ctx.interpret(&input, CodeSource::Text) {
        Ok((_, InterpreterResult::Value(v))) => println!("{v}"),
        Ok((_, InterpreterResult::Continue)) => println!("(no value)"),
        Err(e) => println!("error: {e}"),
    }
}
