//! Memory allocation comparison: sseer vs eventsource-stream, and `String` vs `JsonStr`
//!
//! Run with: `cargo run --example memory_usage --features json`, or `--features std` to skip the JSON tables

use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicIsize, AtomicUsize, Ordering},
};

use bytes::Bytes;
use futures::stream::{self, StreamExt};
struct CountingAllocator {
    /// Total number of alloc() calls
    alloc_count: AtomicUsize,
    /// Total bytes requested via alloc()
    bytes_allocated: AtomicUsize,
    /// Currently live bytes (allocated - deallocated)
    live_bytes: AtomicIsize,
    /// Peak of live_bytes
    peak_live_bytes: AtomicIsize,
    inner: System,
}

impl CountingAllocator {
    const fn new() -> Self {
        Self {
            alloc_count: AtomicUsize::new(0),
            bytes_allocated: AtomicUsize::new(0),
            live_bytes: AtomicIsize::new(0),
            peak_live_bytes: AtomicIsize::new(0),
            inner: System,
        }
    }

    fn reset(&self) {
        self.alloc_count.store(0, Ordering::Relaxed);
        self.bytes_allocated.store(0, Ordering::Relaxed);
        self.live_bytes.store(0, Ordering::Relaxed);
        self.peak_live_bytes.store(0, Ordering::Relaxed);
    }

    fn snapshot(&self) -> AllocStats {
        AllocStats {
            alloc_count: self.alloc_count.load(Ordering::Relaxed),
            bytes_allocated: self.bytes_allocated.load(Ordering::Relaxed),
            peak_live_bytes: self.peak_live_bytes.load(Ordering::Relaxed).max(0) as usize,
        }
    }
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let size = layout.size();
        self.alloc_count.fetch_add(1, Ordering::Relaxed);
        self.bytes_allocated.fetch_add(size, Ordering::Relaxed);

        let new_live = self.live_bytes.fetch_add(size as isize, Ordering::Relaxed) + size as isize;
        let mut peak = self.peak_live_bytes.load(Ordering::Relaxed);
        while new_live > peak {
            match self.peak_live_bytes.compare_exchange_weak(
                peak,
                new_live,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(actual) => peak = actual,
            }
        }
        unsafe { self.inner.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        self.live_bytes
            .fetch_sub(layout.size() as isize, Ordering::Relaxed);
        unsafe { self.inner.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: CountingAllocator = CountingAllocator::new();

#[derive(Debug, Clone, Copy)]
struct AllocStats {
    alloc_count: usize,
    bytes_allocated: usize,
    peak_live_bytes: usize,
}

const CHUNK_SIZE: usize = 128;

fn load_chunks(bytes: &[u8]) -> Vec<Bytes> {
    bytes
        .chunks(CHUNK_SIZE)
        .map(Bytes::copy_from_slice)
        .collect()
}

fn load_aligned(bytes: &[u8]) -> Vec<Bytes> {
    let mut chunks = Vec::new();
    let mut start = 0;
    while let Some(pos) = memchr::memchr(b'\n', &bytes[start..]) {
        let end = start + pos + 1;
        chunks.push(Bytes::copy_from_slice(&bytes[start..end]));
        start = end;
    }
    if start < bytes.len() {
        chunks.push(Bytes::copy_from_slice(&bytes[start..]));
    }
    chunks
}

fn measure(f: impl Fn()) -> AllocStats {
    // warm up
    f();

    ALLOC.reset();
    f();

    ALLOC.snapshot()
}

fn measure_sseer_bytes(chunks: &[Bytes]) -> AllocStats {
    measure(|| {
        futures::executor::block_on(async {
            let s = stream::iter(chunks.iter().cloned().map(Ok::<_, ()>));
            let mut es = sseer::event_stream::EventStream::new(s);
            while let Some(item) = es.next().await {
                drop(item);
            }
        });
    })
}

fn measure_eventsource_stream(chunks: &[Bytes]) -> AllocStats {
    measure(|| {
        futures::executor::block_on(async {
            let s = stream::iter(chunks.iter().cloned().map(Ok::<_, ()>));
            let mut es = eventsource_stream::EventStream::new(s);
            while let Some(item) = es.next().await {
                drop(item);
            }
        });
    })
}

fn fmt_bytes(n: usize) -> String {
    if n >= 1024 * 1024 {
        format!("{:.1} MiB", n as f64 / (1024.0 * 1024.0))
    } else if n >= 1024 {
        format!("{:.1} KiB", n as f64 / 1024.0)
    } else {
        format!("{n} B")
    }
}

fn fmt_ratio(baseline: usize, value: usize) -> String {
    if value == 0 {
        if baseline == 0 {
            "**1.0x**".to_string()
        } else {
            "**\u{221e}**".to_string()
        }
    } else {
        format!("**{:.1}x**", baseline as f64 / value as f64)
    }
}

fn print_row(
    workload: &str,
    chunking: &str,
    metric: &str,
    baseline: usize,
    bytes: usize,
    fmt: fn(usize) -> String,
) {
    println!(
        "| {workload} | {chunking} | {metric} | {} | {} ({}) |",
        fmt(baseline),
        fmt(bytes),
        fmt_ratio(baseline, bytes),
    );
}

fn fmt_count(n: usize) -> String {
    if n >= 1_000_000 {
        format!(
            "{},{:03},{:03}",
            n / 1_000_000,
            (n / 1_000) % 1_000,
            n % 1_000
        )
    } else if n >= 1_000 {
        format!("{},{:03}", n / 1_000, n % 1_000)
    } else {
        format!("{n}")
    }
}

fn print_section(workload: &str, chunking: &str, baseline: AllocStats, bytes: AllocStats) {
    print_row(
        workload,
        chunking,
        "alloc calls",
        baseline.alloc_count,
        bytes.alloc_count,
        fmt_count,
    );
    print_row(
        workload,
        chunking,
        "total bytes",
        baseline.bytes_allocated,
        bytes.bytes_allocated,
        fmt_bytes,
    );
    print_row(
        workload,
        chunking,
        "peak live",
        baseline.peak_live_bytes,
        bytes.peak_live_bytes,
        fmt_bytes,
    );
}

fn main() {
    let data_sets: &[(&str, &[u8])] = &[
        ("mixed", include_bytes!("../bench_data/mixed.bin")),
        ("ai_stream", include_bytes!("../bench_data/ai_stream.bin")),
    ];

    println!("| Workload | Chunking | Metric | eventsource-stream | sseer |");
    println!("|---|---|---|---|---|");

    for &(name, data) in data_sets {
        let unaligned = load_chunks(data);
        let aligned = load_aligned(data);

        let bytes_unaligned = measure_sseer_bytes(&unaligned);
        let bytes_aligned = measure_sseer_bytes(&aligned);
        let es_unaligned = measure_eventsource_stream(&unaligned);
        let es_aligned = measure_eventsource_stream(&aligned);

        print_section(
            name,
            &format!("unaligned ({CHUNK_SIZE}B)"),
            es_unaligned,
            bytes_unaligned,
        );
        print_section(name, "line-aligned", es_aligned, bytes_aligned);
    }

    #[cfg(feature = "json")]
    json::print_tables();
}

#[cfg(feature = "json")]
mod json {
    use super::{
        ALLOC, AllocStats, Bytes, CHUNK_SIZE, Ordering, StreamExt, fmt_bytes, fmt_ratio, measure,
        print_section, stream,
    };
    use serde::{
        Deserialize,
        de::{DeserializeOwned, IgnoredAny},
    };
    use sseer::{
        EventStream,
        json_stream::{JsonStr, JsonStream},
        str::Str,
    };

    const AI_STREAM: &str = include_str!("../bench_data/ai_stream.bin");

    /// Roughly what you'd write to read the events in `ai_stream.bin`, generic so we can swap out the string type
    #[allow(dead_code)] // we only look at the delta
    #[derive(Debug, Deserialize)]
    struct Delta<S> {
        r#type: S,
        item_id: S,
        #[serde(alias = "text")]
        delta: S,
        sequence_number: u64,
    }

    /// The events in `ai_stream.bin` that are complete JSON, some are cut short to hit a certain length
    fn ai_stream_json() -> String {
        AI_STREAM
            .lines()
            .filter_map(|line| line.strip_prefix("data: "))
            .filter(|data| serde_json::from_str::<IgnoredAny>(data).is_ok())
            .map(|data| format!("data: {data}\n\n"))
            .collect()
    }

    /// [`ai_stream_json`] but every delta contains a newline, which can't be deserialized without copying
    fn ai_stream_json_escaped() -> String {
        ai_stream_json()
            .replace(r#""delta":""#, r#""delta":"\n"#)
            .replace(r#""text":""#, r#""text":"\n"#)
    }

    fn chunks(data: &str, size: usize) -> Vec<Bytes> {
        data.as_bytes()
            .chunks(size)
            .map(Bytes::copy_from_slice)
            .collect()
    }

    const HTTP_CHUNK_SIZE: usize = 16 * 1024;

    fn for_each<S: DeserializeOwned>(
        chunks: impl IntoIterator<Item = Bytes>,
        mut f: impl FnMut(Delta<S>),
    ) {
        futures::executor::block_on(async {
            let s = stream::iter(chunks.into_iter().map(Ok::<_, ()>));
            let mut stream = JsonStream::<Delta<S>, _>::new_default(EventStream::new(s));
            while let Some(item) = stream.next().await {
                f(item.unwrap());
            }
        });
    }

    /// Deserialize each event then drop it
    fn measure_dropped<S: DeserializeOwned>(chunks: &[Bytes]) -> AllocStats {
        measure(|| for_each::<S>(chunks.iter().cloned(), drop))
    }

    /// Hold on to just the delta of each event, returns how many bytes are still live once the stream is gone.
    /// The chunks are allocated in here so they count if something is keeping them alive
    fn measure_kept<S: DeserializeOwned, K>(
        data: &str,
        chunk_size: usize,
        keep: impl Fn(S) -> K,
    ) -> usize {
        ALLOC.reset();
        let mut kept = Vec::new();
        for_each::<S>(chunks(data, chunk_size), |event| {
            kept.push(keep(event.delta))
        });
        let live = ALLOC.live_bytes.load(Ordering::Relaxed);
        drop(kept);
        live.max(0) as usize
    }

    pub fn print_tables() {
        let data_sets = [
            ("ai_stream", ai_stream_json()),
            ("ai_stream (escaped)", ai_stream_json_escaped()),
        ];
        let chunkings = [
            (format!("unaligned ({CHUNK_SIZE}B)"), CHUNK_SIZE),
            ("unaligned (16KiB)".to_string(), HTTP_CHUNK_SIZE),
        ];

        println!();
        println!("| Workload | Chunking | Metric | String | JsonStr |");
        println!("|---|---|---|---|---|");
        for (name, data) in &data_sets {
            for (chunking, size) in &chunkings {
                let chunks = chunks(data, *size);
                print_section(
                    name,
                    chunking,
                    measure_dropped::<String>(&chunks),
                    measure_dropped::<JsonStr>(&chunks),
                );
            }
        }

        println!();
        println!("| Workload | Chunking | String | JsonStr | JsonStr, detached |");
        println!("|---|---|---|---|---|");
        for (name, data) in &data_sets {
            for (chunking, size) in &chunkings {
                let string = measure_kept(data, *size, |s: String| s);
                let json_str = measure_kept(data, *size, |s: JsonStr| s);
                let detached = measure_kept(data, *size, |s: JsonStr| -> Str { s.0.detach() });
                println!(
                    "| {name} | {chunking} | {} | {} ({}) | {} ({}) |",
                    fmt_bytes(string),
                    fmt_bytes(json_str),
                    fmt_ratio(string, json_str),
                    fmt_bytes(detached),
                    fmt_ratio(string, detached),
                );
            }
        }
    }
}
