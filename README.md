# pauth-mini

A small C/Rust program that shows what function pointer type discrimination adds
to pointer authentication on `aarch64-unknown-linux-pauthtest`.

## The code

[`src/ops.c`](https://github.com/jchlanda/pauth-mini/blob/main/src/ops.c) keeps
two function pointers of different types in a table, and calls a function
pointer that Rust passes in:

```c
static int32_t add(int32_t a, int32_t b) { return a + b; }
static int32_t negate(int32_t a) { return -a; }

struct OpsTable {
  int32_t (*binop)(int32_t, int32_t);
  int32_t (*unop)(int32_t);
};

struct OpsTable ops = {add, negate};

int32_t apply(int32_t (*f)(int32_t, int32_t), int32_t a, int32_t b) {
  return f(a, b);
}
```

[`src/main.rs`](https://github.com/jchlanda/pauth-mini/blob/main/src/main.rs)
makes three calls:

```rust
(ops.binop)(6, 7)                                  // 1. Rust calls a pointer signed by Clang.

apply(rust_mul, 6, 7)                              // 2. C calls a pointer signed by rustc.

ops.binop = transmute::<UnOp, BinOp>(ops.unop);    // 3. Put the wrong-typed pointer into the
(ops.binop)(6, 7)                                  //    slot, and call it.
```

[`build.rs`](https://github.com/jchlanda/pauth-mini/blob/main/build.rs) compiles
`ops.c` into `libops.so` with the `pauthtest` Clang wrapper, adding
`-fptrauth-function-pointer-type-discrimination` exactly when the `rustflags`
enable it in rustc, so both languages always use the same schema.

## Running

```sh
cargo run-default        # No pointer authentication (aarch64-unknown-linux-gnu).
cargo run-pauth          # PAuth: every function pointer signed with 0 discriminator.
cargo run-pauth-tydisc   # PAuth + function pointer type discrimination.
```

Each PAuth mode needs its own toolchain: a Clang wrapper and a rustc, because
everything that is linked into one program must agree on type discrimination.

Where those live is machine-specific, so before the first run:

```sh
cp .cargo/pauth.toml.example        .cargo/pauth.toml          # without type discrimination
cp .cargo/pauth-tydisc.toml.example .cargo/pauth-tydisc.toml   # with it
```
Then fill in the paths in both files.

The aliases in
[`.cargo/config.toml`](https://github.com/jchlanda/pauth-mini/blob/main/.cargo/config.toml)
pass these files to `cargo` with `--config`. If missing, `cargo` fails with

> failed to parse value from --config argument `.cargo/pauth.toml` as a dotted
> key expression.

| Output line | default | PAuth | PAuth + type discrimination |
|-------------|---------|-------|-----------------------------|
| `Rust -> C: ops.binop(6, 7)` | 13 | 13 | 13 |
| `C -> Rust: apply(rust_mul, 6, 7)` | 42 | 42 | 42 |
| `ops.binop(6, 7)` with `unop` in the slot | -6 | -6 | **SIGILL** |

## What the CPU executes

The listings below are from the release builds of all three modes. The
discriminators are:
* `0xf6bd` for `int32_t (*)(int32_t, int32_t)` (`BinOp`),
* `0x0ba5` for `int32_t (*)(int32_t)` (`UnOp`),
* `0` for both `BinOp` and `UnOp` without type discrimination.

Clang and rustc compute the values independently and agree on them.

### Load time: the `ops` table is signed

`ops` holds the addresses of `add` and `negate`, which are only known once
`libops.so` is loaded. Each slot has a dynamic relocation, and with PAuth it's a
signed one. The signing schema waits in the slot itself until the dynamic linker
(Musl's `libc.so`) overwrites it with the signed pointer:

| Slot | default | PAuth | PAuth + type discrimination |
|------|---------|-------|-----------------------------|
| `ops.binop` (`add`) | `R_AARCH64_RELATIVE` | `R_AARCH64_AUTH_RELATIVE`, schema IA, disc 0 | `R_AARCH64_AUTH_RELATIVE`, schema IA, disc **0xf6bd** |
| `ops.unop` (`negate`) | `R_AARCH64_RELATIVE` | `R_AARCH64_AUTH_RELATIVE`, schema IA, disc 0 | `R_AARCH64_AUTH_RELATIVE`, schema IA, disc **0x0ba5** |

In type discriminated build, raw slot contents before relocation:

```
ops.binop   0x0000f6bd00000000   key IA, discriminator 0xf6bd, no address diversity
ops.unop    0x00000ba500000000   key IA, discriminator 0x0ba5, no address diversity
```

In the 0-discriminated build both are `0x0000000000000000`.

### 1. Rust calls C: `(ops.binop)(6, 7)`

In `pauth_mini::main`:

```
default                  PAuth                    PAuth + type discrimination
ldr  x19, [GOT: &ops]    ldr  x19, [GOT: &ops]    ldr  x19, [GOT: &ops]
ldr  x8, [x19]           ldr  x8, [x19]           ldr  x8, [x19]          // ops.binop
                                                  mov  x17, #0xf6bd       // BinOp's discriminator
blr  x8                  blraaz x8                blraa x8, x17           // authenticate + call
```

`blraa`/`blraaz` authenticate the pointer with key IA and the given
discriminator (0 for `blraaz`) and branch only if it's valid. rustc's `0xf6bd`
matches the `0xf6bd` the pointer was signed with for C, so `add` runs and
returns `13`.

### 2. C calls Rust: `apply(rust_mul, 6, 7)`

Rust signs `rust_mul` when it takes its address, with the discriminator of its
own signature:

```
default                  PAuth                    PAuth + type discrimination
adrp/add x0, rust_mul    adr  x16, rust_mul       adr  x16, rust_mul
                         paciza x16               mov  x17, #0xf6bd
                                                  pacia x16, x17          // sign with 0xf6bd
                         mov  x0, x16             mov  x0, x16
bl   apply@plt           bl   apply@plt           bl   apply@plt
```

`apply` tail-calls it with the discriminator Clang computes for:
`int32_t (*)(int32_t, int32_t)`:

```
default                  PAuth                    PAuth + type discrimination
mov  x3, x0              mov  x3, x0              mov  x3, x0
mov  w0, w1              mov  w0, w1              mov  w0, w1
mov  w1, w2              mov  w1, w2              mov  w1, w2
                                                  mov  x16, #0xf6bd
br   x3                  braaz x3                 braa x3, x16            // authenticate + jump
```

Both sides use `0xf6bd`, so `rust_mul` runs and returns `42`.

### 3. The substitution: `ops.binop = transmute(ops.unop)`, then call

```
ldr  x8, [x19, #0x8]     // ops.unop (negate)
str  x8, [x19]           // stored into ops.binop
...
ldr  x8, [x19]
mov  w0, #0x6
mov  w1, #0x7
mov  x17, #0xf6bd        // (type discrimination build only)
blraa x8, x17            // <- SIGILL with type discrimination
```

The (transmuted) copy is the same in every build. The call is the same as in
step 1:

- **default** (`blr x8`): nothing is checked. `negate(6)` runs, ignores the
  second argument, and returns `-6`.
- **PAuth** (`blraaz x8`): `negate` is signed with discriminator 0, which is
  what `blraaz` checks. It's valid, so the call goes through and returns `-6`.
- **PAuth + type discrimination** (`blraa x8, x17`): `negate` is signed with
  `0x0ba5`, but authenticated with `0xf6bd`. On a CPU with `FEAT_FPACCOMBINE`
  the failing `blraa` traps with `SIGILL`. Without it, `blraa` branches to a
  poisoned address and the process dies with `SIGSEGV`.
