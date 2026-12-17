//! Measures what [`JsonStr`] gains over `String` as the strings being deserialized change. Each group varies one
//! condition and holds the others at their default.
//!
//! This is just the deserialization, the cost of getting an event out of the stream is the same either way.
//!
//! Run with: `cargo bench --bench json_stream --features json`

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use sseer::{
    json_stream::{self, JsonStr},
    str::Str,
};

// the default allocator on Windows is slow enough to drown out everything else
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[derive(Clone, Copy)]
struct Workload {
    /// Number of strings in the document
    count: usize,
    /// Length of each string once deserialized
    len: usize,
    /// Percentage of strings containing an escape, which `JsonStr` has to copy
    escaped_percent: usize,
}

const DEFAULT: Workload = Workload {
    count: 32,
    len: 64,
    escaped_percent: 0,
};

impl Workload {
    /// Array of `count` strings, with the escaped ones spread evenly throughout
    fn json(self) -> Str {
        let plain = "x".repeat(self.len);
        let mut escaped = plain.clone();
        escaped.replace_range(self.len / 2..self.len / 2 + 1, "\n");

        let strings = (0..self.count)
            .map(|i| {
                let escaped_before = |i| i * self.escaped_percent / 100;
                if escaped_before(i + 1) > escaped_before(i) {
                    &escaped
                } else {
                    &plain
                }
            })
            .collect::<Vec<_>>();
        serde_json::to_string(&strings).unwrap().into()
    }
}

fn bench_workloads(
    c: &mut Criterion,
    group: &str,
    workloads: impl IntoIterator<Item = (usize, Workload)>,
) {
    let mut group = c.benchmark_group(group);

    for (param, workload) in workloads {
        let json = workload.json();
        group.throughput(Throughput::Elements(workload.count as u64));

        group.bench_with_input(BenchmarkId::new("String", param), &json, |b, json| {
            b.iter(|| serde_json::from_str::<Vec<String>>(json).unwrap());
        });
        group.bench_with_input(BenchmarkId::new("JsonStr", param), &json, |b, json| {
            b.iter(|| json_stream::from_str::<Vec<JsonStr>>(json).unwrap());
        });
    }

    group.finish();
}

fn bench_escaped_percent(c: &mut Criterion) {
    let workloads = [0, 25, 50, 75, 100].map(|escaped_percent| {
        let workload = Workload {
            escaped_percent,
            ..DEFAULT
        };
        (escaped_percent, workload)
    });
    bench_workloads(c, "json_escaped_percent", workloads);
}

fn bench_string_len(c: &mut Criterion) {
    let workloads = [8, 64, 512, 4096, 32768].map(|len| (len, Workload { len, ..DEFAULT }));
    bench_workloads(c, "json_string_len", workloads);
}

fn bench_string_count(c: &mut Criterion) {
    let workloads = [1, 8, 64, 512, 4096].map(|count| (count, Workload { count, ..DEFAULT }));
    bench_workloads(c, "json_string_count", workloads);
}

criterion_group!(
    benches,
    bench_escaped_percent,
    bench_string_len,
    bench_string_count
);
criterion_main!(benches);
