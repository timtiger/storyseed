fn main() {
    // LLVM-MinGW otherwise resolves the import libraries on a developer's PATH.
    // Use the toolchain archives so a packaged engine can run on a clean machine.
    if std::env::var("TARGET").is_ok_and(|t| t.ends_with("-windows-gnullvm")) {
        for lib in ["libc++.a", "libc++abi.a", "libunwind.a"] {
            println!("cargo:rustc-link-lib=static:+verbatim={lib}");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}
