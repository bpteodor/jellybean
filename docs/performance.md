# Performance

Measurements behind the QEMU defaults Jellybean picks. All numbers come from one host:
**Apple M5 Max (18 cores, 64 GB), macOS 27, QEMU 11.2.0 (Homebrew)**. They are
wall-clock times, so expect a few percent of noise; each is the median of three runs
unless noted.

## x86 guests under emulation (TCG)

**Benchmark:** the Alpine 3.25.1 "virt" x86_64 live ISO, from QEMU start to the
`login:` prompt on the serial console. UEFI firmware, 2 cores, 1 GiB, q35, no network,
headless. Reproduce with:

```sh
scripts/fetch-test-images.sh
cargo test --release -p jellybean-core --test bench_tcg -- --ignored --nocapture
```

| Variant | `-accel` | `-cpu` | Median | Min | Max |
|---|---|---|---|---|---|
| single-threaded TCG | `tcg,thread=single` | `max` | 12.3 s | 12.2 s | 12.3 s |
| **before** (M2–M6 default) | `tcg,thread=multi` | `max` | 10.8–11.3 s | 10.8 s | 11.5 s |
| translation cache 256 MiB | `tcg,thread=multi,tb-size=256` | `max` | 11.0 s | 10.9 s | 11.2 s |
| translation cache 2 GiB | `tcg,thread=multi,tb-size=2048` | `max` | 11.0 s | 10.8 s | 11.2 s |
| `max` without 5-level paging | `tcg,thread=multi` | `max,-la57` | 10.9 s | 10.8 s | 11.1 s |
| `max` without AVX | `tcg,thread=multi` | `max,-avx,-avx2,-avx512f` | 11.1 s | 11.0 s | 11.2 s |
| 4 cores | `tcg,thread=multi` | `max` | 11.1 s | 10.8 s | 11.2 s |
| Haswell | `tcg,thread=multi` | `Haswell-v4` | 13.9 s | 13.9 s | 14.8 s |
| Skylake | `tcg,thread=multi` | `Skylake-Client-v4` | 13.9 s | 13.7 s | 13.9 s |
| Nehalem | `tcg,thread=multi` | `Nehalem-v2` | 12.4 s | 12.2 s | 12.6 s |
| basic x86-64 (v1) | `tcg,thread=multi` | `qemu64` | 9.7 s | 9.5 s | 9.8 s |
| **after**: x86-64-v2 on qemu64 | `tcg,thread=multi` | `qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt,+3dnowprefetch` | **9.5 s** | 9.4 s | 9.6 s |

What this means for the defaults:

- **Multi-threaded TCG** (`thread=multi`, one host thread per guest core) stays on: it
  is 12 % faster than single-threaded even for a 2-core boot.
- **Translation cache size** (`tb-size`) makes no measurable difference: QEMU's
  default is kept.
- **CPU model**: "Best available" (`host` in `vm.toml`) for an x86 guest under TCG is
  now `qemu64` with the x86-64-v2 features (SSSE3, SSE4.1/4.2, POPCNT) and PrefetchW,
  which Windows 10/11 and current Linux distributions require. It boots **about 15 %
  faster than `max`**. Named Intel models are slower still, and also print warnings
  about features TCG cannot emulate (PCID, TSC deadline, …).
- `max` remains a choice ("Every feature (max)") for software that needs AVX and
  newer instructions. The Windows presets use it, for compatibility.
- More cores barely shorten a boot (it is mostly serial), but they help a busy guest.
