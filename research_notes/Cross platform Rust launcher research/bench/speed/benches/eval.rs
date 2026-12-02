use criterion::{black_box, criterion_group, criterion_main, Criterion};
use numbat::module_importer::BuiltinModuleImporter;
use numbat::resolver::CodeSource;

// (label, fend syntax, numbat syntax, rink syntax)
const CASES: &[(&str, &str, &str, &str)] = &[
    ("arith", "(2 + 3) * 4 / 7 - 1.5^2", "(2 + 3) * 4 / 7 - 1.5^2", "(2 + 3) * 4 / 7 - 1.5^2"),
    ("unit_conv", "5 km to miles", "5 km -> miles", "5 km -> miles"),
    ("compound_units", "60 mph * 2.5 hours to km", "60 mph * 2.5 hours -> km", "60 mph * 2.5 hours -> km"),
    ("functions", "(sin(pi/4))^2 + sqrt(2)", "(sin(pi/4))^2 + sqrt(2)", "(sin(pi/4))^2 + sqrt(2)"),
    ("non_math_reject", "hello world", "hello world", "hello world"),
];

fn numbat_ctx() -> numbat::Context {
    let mut ctx = numbat::Context::new(BuiltinModuleImporter::default());
    let _ = ctx.interpret("use prelude", CodeSource::Internal).unwrap();
    ctx
}

fn startup(c: &mut Criterion) {
    let mut g = c.benchmark_group("startup");
    g.sample_size(20);
    g.bench_function("fend_core", |b| b.iter(|| black_box(fend_core::Context::new())));
    g.bench_function("fend_core_first_eval", |b| {
        b.iter(|| {
            let mut ctx = fend_core::Context::new();
            black_box(fend_core::evaluate("5 km to miles", &mut ctx).unwrap().get_main_result().len())
        })
    });
    g.bench_function("numbat_prelude", |b| b.iter(|| black_box(numbat_ctx())));
    g.bench_function("rink_core", |b| b.iter(|| black_box(rink_core::simple_context().unwrap())));
    g.finish();
}

fn eval(c: &mut Criterion) {
    for (label, f, n, r) in CASES {
        let mut g = c.benchmark_group(format!("eval/{label}"));
        let mut fctx = fend_core::Context::new();
        g.bench_function("fend_core", |b| {
            b.iter(|| black_box(fend_core::evaluate(black_box(f), &mut fctx).map(|r| r.get_main_result().len()).ok()))
        });
        let mut nctx = numbat_ctx();
        g.bench_function("numbat", |b| {
            b.iter(|| {
                black_box(match nctx.interpret(black_box(n), CodeSource::Text) {
                    Ok((_, numbat::InterpreterResult::Value(v))) => Some(v.to_string().len()),
                    _ => None,
                })
            })
        });
        // numbat contexts accumulate state on each interpret; also measure on a cloned ctx
        let base = numbat_ctx();
        g.bench_function("numbat_clone_ctx", |b| {
            b.iter(|| {
                let mut c2 = base.clone();
                black_box(match c2.interpret(black_box(n), CodeSource::Text) {
                    Ok((_, numbat::InterpreterResult::Value(v))) => Some(v.to_string().len()),
                    _ => None,
                })
            })
        });
        let mut rctx = rink_core::simple_context().unwrap();
        g.bench_function("rink_core", |b| {
            b.iter(|| black_box(rink_core::one_line(&mut rctx, black_box(r)).map(|s| s.len()).ok()))
        });
        g.finish();
    }
}

criterion_group!(benches, startup, eval);
criterion_main!(benches);
