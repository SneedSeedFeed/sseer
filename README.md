# `sseer` (sse - er)

## What?
A collection of utilities for getting Events out of your SSE streams

## Why?
As a bit of a learning project, in making a 'real' rust crate. Also got to learn a bit about the async ecosystem and hopefully make some improvements over the original code `reqwest-eventsource` and `eventsource-stream` by Julian Popescu

## How?
With `reqwest`:
```rust
let request = client.get("https://example.com/events");
let mut event_source = EventSource::new(request)?;
while let Some(result) = event_source.next().await { 
    // your code here :3
}
```
Make an EventSource stream over your `RequestBuilder` and it turns into a `Stream`. Or if you want to handle it yourself then hit up the `event_stream` module for a `Stream` that parses bytes into `Event`s. Or use the `parser` module if you want to parse it yourself.
```rust
let mut event_stream = EventStream::new(stream);
```

## No `std`?
Yes, without the `reqwest` feature it's all no_std. 

## Benches
Benches were run on my personal computer with 96GB of 6000Mhz DDR5 + Ryzen 9 9950X3D. We benchmark against eventsource-stream as a baseline since that's the main competitor and the inspiration I hoped to do better than, and the ratios are compared to it.

### parse_line
For these benches we just run the parser on a single line of different types. The main difference we get is on long lines such as the "big 1024-byte line" benchmark, since we use `memchr` instead of `nom` for the parser any benchmarks involving long lines are weighted in our favour.

| Line type | eventsource-stream | sseer |
|---|---|---|
| data field | 31.8ns | 5.2ns (**6.1x**) |
| comment | 18.9ns | 5.0ns (**3.8x**) |
| event field | 28.4ns | 7.3ns (**3.9x**) |
| id field | 23.1ns | 5.5ns (**4.2x**) |
| empty line | 17.1ns | 4.1ns (**4.1x**) |
| no value | 21.0ns | 5.2ns (**4.0x**) |
| no space | 25.8ns | 6.5ns (**3.9x**) |
| big 1024-byte line | 617.6ns | 12.0ns (**51x**) |

### event_stream
These benchmarks run the full stream implementation across some sample events in two conditions: events aligned to line boundaries (thus more individual stream items) and 'dumb' 128 byte chunks.
- mixed is just a sort of random mixed set of different line types, with no particularly long data lines. 512 events.
- ai_stream has its line lengths and ratios based on some responses I captured from OpenRouter, so is almost entirely made of data lines with some being quite long and some quite short. 512 events.
- evenish_distribution just takes our data, comment, event and id field lines we use in the parse_line benchmark and stacks them end to end 128 times and also splits into 128 byte chunks.

| Workload | Chunking | eventsource-stream | sseer |
|---|---|---|---|
| mixed | unaligned | 188.1µs | 103.2µs (**1.8x**) |
| mixed | line-aligned | 231.1µs | 112.9µs (**2.0x**) |
| ai_stream | unaligned | 342.9µs | 72.3µs (**4.7x**) |
| ai_stream | line-aligned | 201.2µs | 64.0µs (**3.1x**) |
| evenish_distribution | unaligned | 51.5µs | 32.8µs (**1.6x**) |

### json_stream
These compare deserializing a JSON array into `String`s with `serde_json::from_str` against `JsonStr`s with `json_stream::from_str`, run with `cargo bench --bench json_stream --features json`. `JsonStr` slices out of the event it came from rather than copying, unless the string contains an escape such as `\n`. Each table varies one thing, otherwise it's 32 strings of 64 bytes with no escapes.

`JsonStr` swaps an allocation for a reference count, so how it does comes down to the allocator. The benches use mimalloc, and I've included the Windows default allocator for comparison. With mimalloc it only pays off for long strings, so reach for it to cut allocations rather than expecting it to always be faster.

How many of the strings contain an escape:

| Escaped | String (mimalloc) | JsonStr (mimalloc) | String (Windows) | JsonStr (Windows) |
|---|---|---|---|---|
| 0% | 562ns | 609ns (**0.9x**) | 1.31µs | 810ns (**1.6x**) |
| 25% | 645ns | 658ns (**1.0x**) | 1.39µs | 902ns (**1.5x**) |
| 50% | 684ns | 685ns (**1.0x**) | 1.44µs | 1.20µs (**1.2x**) |
| 75% | 731ns | 728ns (**1.0x**) | 1.52µs | 1.40µs (**1.1x**) |
| 100% | 748ns | 753ns (**1.0x**) | 1.85µs | 1.53µs (**1.2x**) |

Length of each string:

| Length | String (mimalloc) | JsonStr (mimalloc) | String (Windows) | JsonStr (Windows) |
|---|---|---|---|---|
| 8 | 400ns | 546ns (**0.7x**) | 1.37µs | 529ns (**2.6x**) |
| 64 | 573ns | 618ns (**0.9x**) | 1.27µs | 682ns (**1.9x**) |
| 512 | 1.61µs | 1.59µs (**1.0x**) | 2.64µs | 1.71µs (**1.5x**) |
| 4096 | 10.9µs | 9.56µs (**1.1x**) | 11.3µs | 9.69µs (**1.2x**) |
| 32768 | 83.8µs | 71.7µs (**1.2x**) | 96.9µs | 71.0µs (**1.4x**) |

Number of strings:

| Strings | String (mimalloc) | JsonStr (mimalloc) | String (Windows) | JsonStr (Windows) |
|---|---|---|---|---|
| 1 | 28.7ns | 28.9ns (**1.0x**) | 64.7ns | 44.8ns (**1.4x**) |
| 8 | 140.6ns | 158.0ns (**0.9x**) | 331.9ns | 188.3ns (**1.8x**) |
| 64 | 1.07µs | 1.21µs (**0.9x**) | 2.50µs | 1.26µs (**2.0x**) |
| 512 | 7.85µs | 9.30µs (**0.8x**) | 18.0µs | 9.20µs (**2.0x**) |
| 4096 | 65.9µs | 73.9µs (**0.9x**) | 131.7µs | 72.7µs (**1.8x**) |

### Memory
This is available under the example with `cargo run --example memory_usage --features json`. I just use a global allocator that tracks calls to alloc and stores some stats, it's probably not perfectly accurate but hopefully it lets you get the gist. The main advantage `sseer` has over `eventsource-stream` is that we use `bytes::Bytes` as much as possible to reduce allocation, and we also avoid allocating a buffer for the data line in cases where there's only one data line. Because the stream accepts anything `Into<Bytes>` (so `bytes::Bytes` and `Vec<u8>` convert for free), we slice events straight out of the incoming chunk and avoid allocating any time a stream item completes a line, hence why the line-aligned case looks so good for us

| Workload | Chunking | Metric | eventsource-stream | sseer |
|---|---|---|---|---|
| mixed | unaligned (128B) | alloc calls | 4,753 | 535 (**8.9x**) |
| mixed | unaligned (128B) | total bytes | 188.1 KiB | 34.2 KiB (**5.5x**) |
| mixed | unaligned (128B) | peak live | 488 B | 739 B (**0.7x**) |
| mixed | line-aligned | alloc calls | 6,034 | 306 (**19.7x**) |
| mixed | line-aligned | total bytes | 92.8 KiB | 11.5 KiB (**8.1x**) |
| mixed | line-aligned | peak live | 171 B | 93 B (**1.8x**) |
| ai_stream | unaligned (128B) | alloc calls | 4,094 | 7 (**584.9x**) |
| ai_stream | unaligned (128B) | total bytes | 669.2 KiB | 7.9 KiB (**84.6x**) |
| ai_stream | unaligned (128B) | peak live | 6.7 KiB | 6.0 KiB (**1.1x**) |
| ai_stream | line-aligned | alloc calls | 3,576 | 0 (**∞**) |
| ai_stream | line-aligned | total bytes | 515.3 KiB | 0 B (**∞**) |
| ai_stream | line-aligned | peak live | 7.3 KiB | 0 B (**∞**) |

For `JsonStr` against `String` we use the 464 events in ai_stream that are complete JSON, and the escaped version puts a newline in every delta. When every event is dropped before the next:

| Workload | Chunking | Metric | String | JsonStr |
|---|---|---|---|---|
| ai_stream | unaligned (16KiB) | alloc calls | 1,396 | 4 (**349.0x**) |
| ai_stream | unaligned (16KiB) | total bytes | 101.5 KiB | 48.5 KiB (**2.1x**) |
| ai_stream | unaligned (16KiB) | peak live | 48.4 KiB | 48.4 KiB (**1.0x**) |
| ai_stream (escaped) | unaligned (16KiB) | alloc calls | 2,324 | 1,396 (**1.7x**) |
| ai_stream (escaped) | unaligned (16KiB) | total bytes | 140.2 KiB | 121.7 KiB (**1.2x**) |
| ai_stream (escaped) | unaligned (16KiB) | peak live | 48.3 KiB | 48.3 KiB (**1.0x**) |

The catch is that a `JsonStr` keeps the entire chunk it came from alive. This is how much is still live if you hold on to every delta, so use `String` or call `detach` for anything you intend to keep:

| Workload | Chunking | String | JsonStr | JsonStr, detached |
|---|---|---|---|---|
| ai_stream | unaligned (128B) | 46.4 KiB | 167.4 KiB (**0.3x**) | 50.4 KiB (**0.9x**) |
| ai_stream | unaligned (16KiB) | 46.4 KiB | 116.0 KiB (**0.4x**) | 50.4 KiB (**0.9x**) |
