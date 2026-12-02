fn main() {
    let input = std::env::args().nth(1).unwrap_or_else(|| "1 + 1".to_string());
    let mut ctx = rink_core::simple_context().expect("ctx");
    match rink_core::one_line(&mut ctx, &input) {
        Ok(r) => println!("{r}"),
        Err(e) => println!("error: {e}"),
    }
}
