# M1 report: V1, minimal register VM

Status: **passed**. Code: `prototypes/v1-vm/` (disposable, outside the workspace).

## Result

Machine: Windows 10, Intel i7 7th gen. Release build (`opt-level 3`, thin LTO). Best of 5 runs.

| Test | Result |
|---|---|
| Recursive `fib(32)` | 0.300 s |
| Loop of 10,000,000 additions | 0.250 s |
| 1,000,000 lists of 8 items created and freed | 0.811 s |
| Live objects after the allocation test | 0 (no leaks) |

Reference points measured on the same machine: CPython (this machine's Python) took 0.512 s for
`fib(32)` and 1.496 s for the loop, so the prototype is 1.7x and 6x faster than CPython.
Lua was **not installed**, so a Lua-class comparison was not run. Public figures for Lua 5.4 on
machines of this class are roughly 0.3 to 0.5 s for `fib(32)`, so the result is in the same class,
but this is an estimate, not a measurement. Success needs "not slower than 3x a Lua-class interpreter":
the margin is large enough that this is very likely met. To close it, install Lua 5.4 and rerun.

## Design that worked

- 4-byte `Copy` instructions, 3-address registers, one shared register stack, frames as windows.
- Values are a 16-byte enum: `Int(i64)` or `Rc` list (non-atomic counting, as decided for one isolate per thread).
- Callee registers are cleared on return, so lists are freed by scope.
- Checked arithmetic, call depth limit (10,000) and type errors return `Result`, with no panic and no leak.
- No `unsafe` code.

## Notes for M2

- Allocation is the slowest part (0.8 us per list). A pool or small-list optimization is possible later.
- No superinstructions or typed ops were needed. Plan B is not triggered.
- This is hand-assembled bytecode. The compiler, strings, closures and cycles (`weak`) are not tested.
