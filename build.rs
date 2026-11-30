use std::{env, process::Command};

fn main() {
    let out = env::var("OUT_DIR").unwrap();
    let target = env::var("TARGET").unwrap();
    let cc = env::var(format!("CC_{}", target.replace('-', "_"))).unwrap_or("clang".into());

    // Build the C side with type discrimination exactly when rustc has it.
    let type_disc = env::var("CARGO_ENCODED_RUSTFLAGS")
        .unwrap_or_default()
        .contains("+function-pointer-type-discrimination");

    let mut cmd = Command::new(cc);
    cmd.args(["-O2", "-fPIC", "-shared", "src/ops.c", "-o", &format!("{out}/libops.so")]);
    if type_disc {
        cmd.arg("-fptrauth-function-pointer-type-discrimination");
    }
    assert!(cmd.status().unwrap().success());

    println!("cargo:rustc-link-search={out}");
    println!("cargo:rustc-link-lib=dylib=ops");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{out}");
    println!("cargo:rerun-if-changed=src/ops.c");
}
