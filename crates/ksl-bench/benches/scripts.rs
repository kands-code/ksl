//! ksl 脚本的进程内基准.
//!
//! 每个用例编译一次后在新的调度器上重复执行, 不包含进程启动与编译开销.
//! 整进程耗时与峰值内存仍由 `bench/run.sh` 用 hyperfine 测量.
//! `startup` 只描述进程启动, 不进入本基准.

use std::time::Duration;

use criterion::{Criterion, criterion_group, criterion_main};
use ksl_bench::{cases, compile};

fn scripts(c: &mut Criterion) {
    let mut group = c.benchmark_group("scripts");
    group
        .sample_size(10)
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2));
    for path in cases().expect("读取 bench 目录失败") {
        if path.file_stem().is_some_and(|stem| stem == "startup") {
            continue;
        }
        let fixture = compile(&path).unwrap_or_else(|error| panic!("{error}"));
        group.bench_function(fixture.name(), |bencher| {
            bencher.iter(|| {
                fixture
                    .run()
                    .unwrap_or_else(|error| panic!("{}: {error}", fixture.name()));
            });
        });
    }
    group.finish();
}

criterion_group!(benches, scripts);
criterion_main!(benches);
