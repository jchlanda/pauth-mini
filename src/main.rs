// cargo run-default | run-pauth | run-pauth-tydisc (see .cargo/config.toml)
// The last call returns -6 without type discrimination and traps with it.

type BinOp = unsafe extern "C" fn(i32, i32) -> i32;
type UnOp = unsafe extern "C" fn(i32) -> i32;

#[repr(C)]
struct OpsTable {
    binop: BinOp,
    unop: UnOp,
}

#[allow(non_upper_case_globals)]
unsafe extern "C" {
    static mut ops: OpsTable;
    fn apply(f: BinOp, a: i32, b: i32) -> i32;
}

extern "C" fn rust_mul(a: i32, b: i32) -> i32 {
    a * b
}

fn main() {
    unsafe {
        println!("Rust -> C: ops.binop(6, 7) = {}", (ops.binop)(6, 7));

        println!("C -> Rust: apply(rust_mul, 6, 7) = {}", apply(rust_mul, 6, 7));

        // Put the signed `unop` pointer into the `binop` slot. `transmute`
        // keeps the bits, so the pointer stays signed for:
        // `int32_t (*)(int32_t)`.
        ops.binop = std::mem::transmute::<UnOp, BinOp>(ops.unop);
        println!("ops.binop = ops.unop; calling ops.binop(6, 7)...");
        println!("ops.binop(6, 7) = {}", (ops.binop)(6, 7));
    }
}
