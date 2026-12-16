# `sseer` (sse - er)

## What?
A collection of utilities for getting Events out of your SSE streams

## Why?
As a bit of a learning project, in making a 'real' rust crate. Also got to learn a bit about the async ecosystem and hopefully make some improvements over the original code `reqwest-eventsource` and `eventsource-stream` by Julian Popescu.

Also it's a pretty fast and memory efficient SSE implementation if I may say so myself.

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

### Json?
With the `json` feature you can deserialize the data of each event as it comes in:
```rust
#[derive(Deserialize)]
struct Message {
    role: String,
    content: JsonStr, // like a `String`, but slices out of the event's allocation instead of copying where it can
}

let mut messages = JsonStream::<Message, _>::new_default(event_stream);
while let Some(message) = messages.next().await {
    let Message { role, content } = message?;
    println!("{role}: {content}");
}
```

This can save a lot of allocations, but can also be slower. Shorter strings, a good allocator and/or a lot of escaped characters in strings you're better off using another string type like `String`, `Box<str>` and so on. Additionally, holding these `JsonStr`'s into the original allocation can result in the underlying `bytes` holding onto memory for a while so you may wish to use `JsonStr::detach` to copy the data out. As always with performance, benchmark it if it matters and if it doesn't just go with what you know.

If you want to use `JsonStr` but you're accessing the event stream directly already, `json_stream::from_str` works like `serde_json::from_str` but allows `JsonStr` to leverage the allocation.

## No `std`?
By default yes, however enabling `std` (obviously), `reqwest` or `json` will disable no_std.

## Benches
Benches were run on my personal computer with 96GB of 6000Mhz DDR5 + Ryzen 9 9950X3D. We benchmark against eventsource-stream as a baseline since that's the main competitor and the inspiration I hoped to do better than, and the ratios are compared to it. Sadly, my computer is a windows machine and the default allocator is so bad it can swing tests heavily in favour of implementations that don't allocate much like `sseer` so in 0.4.x (and onwards) benchmarks have been regenerated with the lovely `mimalloc` to help close that gap and keep it fair.

### parse_line
For these benches we just run the parser on a single line of different types. The main difference we get is on long lines such as the "big 1024-byte line" benchmark, since we use `memchr` instead of `nom` for the parser any benchmarks involving long lines are weighted in our favour.

| Line type | eventsource-stream | sseer |
|---|---|---|
| data field | 19.3ns | 3.7ns (**5.2x**) |
| comment | 15.2ns | 3.3ns (**4.6x**) |
| event field | 16.3ns | 6.0ns (**2.7x**) |
| id field | 11.9ns | 4.1ns (**2.9x**) |
| empty line | 7.4ns | 3.3ns (**2.3x**) |
| no value | 10.3ns | 3.7ns (**2.8x**) |
| no space | 13.9ns | 5.4ns (**2.6x**) |
| big 1024-byte line | 555.3ns | 10.9ns (**51x**) |

### event_stream
These benchmarks run the full stream implementation across some sample events in two conditions: events aligned to line boundaries (thus more individual stream items) and 'dumb' 128 byte chunks.
- mixed is just a sort of random mixed set of different line types, with no particularly long data lines. 512 events.
- ai_stream has its line lengths and ratios based on some responses I captured from OpenRouter, so is almost entirely made of data lines with some being quite long and some quite short. 512 events.
- evenish_distribution just takes our data, comment, event and id field lines we use in the parse_line benchmark and stacks them end to end 128 times and also splits into 128 byte chunks.

| Workload | Chunking | eventsource-stream | sseer |
|---|---|---|---|
| mixed | unaligned | 72.5µs | 39.2µs (**1.9x**) |
| mixed | line-aligned | 191.0µs | 49.7µs (**3.8x**) |
| ai_stream | unaligned | 240.0µs | 34.4µs (**7.0x**) |
| ai_stream | line-aligned | 191.0µs | 30.4µs (**6.3x**) |
| evenish_distribution | unaligned | 23.1µs | 12.5µs (**1.9x**) |

### json_stream
These compare deserializing a JSON array into `String`s with `serde_json::from_str` against `JsonStr`s with `json_stream::from_str`, run with `cargo bench --bench json_stream --features json`.

Your mileage may vary on these but hopefully this helps paint when `JsonStr` is useful.

How many of the strings contain an escape:

| Escaped | String (mimalloc) | JsonStr (mimalloc) | String (Windows) | JsonStr (Windows) |
|---|---|---|---|---|
| 0% | 555ns | 611ns (**0.9x**) | 1.22µs | 754ns (**1.6x**) |
| 25% | 622ns | 644ns (**1.0x**) | 1.33µs | 930ns (**1.4x**) |
| 50% | 667ns | 673ns (**1.0x**) | 1.36µs | 1.05µs (**1.3x**) |
| 75% | 715ns | 694ns (**1.0x**) | 1.42µs | 1.38µs (**1.0x**) |
| 100% | 740ns | 744ns (**1.0x**) | 1.42µs | 1.49µs (**1.0x**) |

Length of each string:

| Length | String (mimalloc) | JsonStr (mimalloc) | String (Windows) | JsonStr (Windows) |
|---|---|---|---|---|
| 8 | 395ns | 569ns (**0.7x**) | 1.08µs | 539ns (**2.0x**) |
| 64 | 556ns | 613ns (**0.9x**) | 1.22µs | 696ns (**1.8x**) |
| 512 | 1.60µs | 1.58µs (**1.0x**) | 2.59µs | 1.67µs (**1.5x**) |
| 4096 | 10.9µs | 9.35µs (**1.2x**) | 11.3µs | 9.50µs (**1.2x**) |
| 32768 | 81.3µs | 70.2µs (**1.2x**) | 98.5µs | 70.2µs (**1.4x**) |

Number of strings:

| Strings | String (mimalloc) | JsonStr (mimalloc) | String (Windows) | JsonStr (Windows) |
|---|---|---|---|---|
| 1 | 28.3ns | 27.8ns (**1.0x**) | 61.3ns | 45.2ns (**1.4x**) |
| 8 | 142.8ns | 156.2ns (**0.9x**) | 293.7ns | 193.1ns (**1.5x**) |
| 64 | 1.05µs | 1.21µs (**0.9x**) | 2.46µs | 1.32µs (**1.9x**) |
| 512 | 7.58µs | 9.35µs (**0.8x**) | 16.7µs | 9.77µs (**1.7x**) |
| 4096 | 63.1µs | 74.5µs (**0.8x**) | 125.1µs | 77.3µs (**1.6x**) |

### Memory
This is available under the example with `cargo run --example memory_usage --features json`. I just use a global allocator that tracks calls to alloc and stores some stats, it's probably not perfectly accurate but hopefully it lets you get the gist. The main advantage `sseer` has over `eventsource-stream` is that we use `bytes::Bytes` as much as possible to reduce allocation, and we also avoid allocating a buffer for the data line in cases where there's only one data line. We slice events straight out of the incoming chunk and avoid allocating any time a stream item completes a line, hence why the line-aligned case looks so good for us.

| Workload | Chunking | Metric | eventsource-stream | sseer |
|---|---|---|---|---|
| mixed | unaligned (128B) | alloc calls | 4,753 | 329 (**14.4x**) |
| mixed | unaligned (128B) | total bytes | 188.1 KiB | 12.4 KiB (**15.2x**) |
| mixed | unaligned (128B) | peak live | 488 B | 295 B (**1.7x**) |
| mixed | line-aligned | alloc calls | 6,034 | 306 (**19.7x**) |
| mixed | line-aligned | total bytes | 92.8 KiB | 11.5 KiB (**8.1x**) |
| mixed | line-aligned | peak live | 171 B | 93 B (**1.8x**) |
| ai_stream | unaligned (128B) | alloc calls | 4,094 | 6 (**682.3x**) |
| ai_stream | unaligned (128B) | total bytes | 669.2 KiB | 3.9 KiB (**171.0x**) |
| ai_stream | unaligned (128B) | peak live | 6.7 KiB | 3.0 KiB (**2.2x**) |
| ai_stream | line-aligned | alloc calls | 3,576 | 0 (**∞**) |
| ai_stream | line-aligned | total bytes | 515.3 KiB | 0 B (**∞**) |
| ai_stream | line-aligned | peak live | 7.3 KiB | 0 B (**∞**) |

For `JsonStr` against `String` we use the 464 events in ai_stream that are complete JSON, and the escaped version puts a newline in every delta. When every event is dropped before the next:

| Workload | Chunking | Metric | String | JsonStr |
|---|---|---|---|---|
| ai_stream | unaligned (16KiB) | alloc calls | 1,398 | 6 (**233.0x**) |
| ai_stream | unaligned (16KiB) | total bytes | 59.1 KiB | 6.1 KiB (**9.6x**) |
| ai_stream | unaligned (16KiB) | peak live | 5.2 KiB | 5.2 KiB (**1.0x**) |
| ai_stream (escaped) | unaligned (16KiB) | alloc calls | 2,326 | 1,398 (**1.7x**) |
| ai_stream (escaped) | unaligned (16KiB) | total bytes | 94.7 KiB | 76.2 KiB (**1.2x**) |
| ai_stream (escaped) | unaligned (16KiB) | peak live | 4.2 KiB | 4.2 KiB (**1.0x**) |

The catch is that a `JsonStr` keeps the entire chunk it came from alive. This is how much is still live if you hold on to every delta, so use `String` or call `detach` for anything you intend to keep:

| Workload | Chunking | String | JsonStr | JsonStr, detached |
|---|---|---|---|---|
| ai_stream | unaligned (128B) | 46.4 KiB | 145.9 KiB (**0.3x**) | 50.4 KiB (**0.9x**) |
| ai_stream | unaligned (16KiB) | 46.4 KiB | 118.0 KiB (**0.4x**) | 50.4 KiB (**0.9x**) |

<sub><sub><sub>I hope you enjoyed reading this documentation as much as I enjoyed writing it. Thank you for downloading my crate xxx</sub></sub></sub>