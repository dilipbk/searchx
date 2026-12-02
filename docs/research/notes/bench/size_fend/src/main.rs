fn main() {
    let input = std::env::args().nth(1).unwrap_or_else(|| "1 + 1".to_string());
    let mut ctx = fend_core::Context::new();
    match fend_core::evaluate(&input, &mut ctx) {
        Ok(r) => println!("{}", r.get_main_result()),
        Err(e) => println!("error: {e}"),
    }
}
